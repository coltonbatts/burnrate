use chrono::{DateTime, Duration, Utc};
use std::process::Command;
use tauri::AppHandle;
use tauri_plugin_notification::NotificationExt;

use crate::models::{NudgeConfig, NudgeState, QuotaWindow, WindowKind};
use crate::scoring::format_compact_countdown;

#[derive(Debug, Clone)]
pub struct PendingNudge {
    pub title: String,
    pub body: String,
}

/// Evaluate active quota windows against nudge thresholds, respecting snoozes,
/// per-cycle dismissals, and already-notified deduplication keys.
pub fn collect_due_nudges(
    windows: &[QuotaWindow],
    config: &NudgeConfig,
    state: &mut NudgeState,
    now: DateTime<Utc>,
) -> (Vec<PendingNudge>, bool) {
    // Prune stale dedup keys older than 14 days to keep nudges.json tidy.
    let cutoff = now - Duration::days(14);
    let before_len = state.notified_keys.len();
    state.notified_keys.retain(|_, ts| *ts > cutoff);
    state.snoozed_until.retain(|_, until| *until > now);
    let mut state_dirty = state.notified_keys.len() != before_len;

    if !config.notifications_enabled {
        return (Vec::new(), state_dirty);
    }

    let mut due = Vec::new();

    for w in windows {
        // Never spam notifications for mock data or standby windows.
        if w.source_kind == "mock" || w.is_standby {
            continue;
        }
        if w.dismissed_for_cycle || w.snoozed_until.is_some() {
            continue;
        }
        let (Some(resets_at), Some(secs_left)) = (w.resets_at, w.seconds_until_reset) else {
            continue;
        };
        if secs_left <= 0 {
            continue;
        }

        let reset_iso = resets_at.to_rfc3339();
        let mins_left = (secs_left as f64) / 60.0;
        let hours_left = (secs_left as f64) / 3600.0;

        let matched_tier: Option<String> = match w.window_kind {
            WindowKind::FiveHour => {
                if mins_left <= f64::from(config.five_hour_notify_minutes)
                    && w.remaining_percent >= config.five_hour_min_remaining_pct
                {
                    Some(format!("5h-{}m", config.five_hour_notify_minutes))
                } else {
                    None
                }
            }
            WindowKind::Weekly => {
                if w.remaining_percent >= config.weekly_min_remaining_pct {
                    let mut tiers = config.weekly_notify_hours.clone();
                    tiers.sort_unstable();
                    tiers
                        .into_iter()
                        .find(|&tier_h| hours_left <= f64::from(tier_h))
                        .map(|tier_h| format!("wk-{tier_h}h"))
                } else {
                    None
                }
            }
        };

        if let Some(tier) = matched_tier {
            let key = format!("{}|{}|{tier}", w.id, reset_iso);
            if !state.notified_keys.contains_key(&key) {
                state.notified_keys.insert(key.clone(), now);
                state_dirty = true;

                let cd = format_compact_countdown(Some(secs_left));
                let rem = w.remaining_percent.round() as u32;
                let title = format!(
                    "Burnrate · {} {} Expiring",
                    w.provider_label,
                    w.window_kind.short_label()
                );
                let body = format!(
                    "{rem}% unused capacity resets in {cd} ({}). Run a heavy task or snooze in HUD.",
                    w.window_label
                );
                due.push(PendingNudge { title, body });
            }
        }
    }

    (due, state_dirty)
}

/// Dispatch a strictly local macOS notification via Tauri's notification plugin,
/// falling back to native `osascript` Notification Center when unbundled in dev.
pub fn dispatch_local_notification(app: &AppHandle, title: &str, body: &str) -> Result<(), String> {
    let plugin_result = app.notification().builder().title(title).body(body).show();
    if plugin_result.is_ok() {
        return Ok(());
    }

    #[cfg(target_os = "macos")]
    {
        let escaped_title = escape_applescript(title);
        let escaped_body = escape_applescript(body);
        let script = format!(
            "display notification \"{escaped_body}\" with title \"{escaped_title}\""
        );
        let status = Command::new("osascript")
            .arg("-e")
            .arg(&script)
            .status()
            .map_err(|e| format!("Failed invoking osascript notification: {e}"))?;
        if status.success() {
            return Ok(());
        }
        return Err(format!("osascript exited with status {status}"));
    }

    #[cfg(not(target_os = "macos"))]
    {
        plugin_result.map_err(|e| format!("Notification error: {e}"))
    }
}

#[cfg(target_os = "macos")]
fn escape_applescript(input: &str) -> String {
    input
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', " ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{RawQuotaWindow, UrgencyTag};
    use crate::scoring::evaluate_window;

    #[test]
    fn nudge_fires_once_per_cycle_and_respects_dismiss() {
        let now = Utc::now();
        let raw = RawQuotaWindow {
            id: "codex:session".to_string(),
            provider: "codex".to_string(),
            provider_label: "Codex".to_string(),
            window_label: "5-Hour Session".to_string(),
            window_kind: WindowKind::FiveHour,
            window_minutes: 300,
            used_percent: 25.0,
            resets_at: Some(now + Duration::minutes(40)),
            reset_description: None,
            updated_at: Some(now),
            source_kind: "codexbar".to_string(),
        };
        let mut state = NudgeState::default();
        let cfg = NudgeConfig::default();
        let win = evaluate_window(&raw, now, &state);
        assert_eq!(win.urgency_tag, UrgencyTag::Expiring);

        let (first, dirty) = collect_due_nudges(&[win.clone()], &cfg, &mut state, now);
        assert_eq!(first.len(), 1);
        assert!(dirty);

        // Second check in the same cycle must NOT spam again.
        let (second, _) = collect_due_nudges(&[win], &cfg, &mut state, now);
        assert!(second.is_empty());
    }
}
