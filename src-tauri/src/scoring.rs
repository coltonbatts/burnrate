use chrono::{DateTime, Utc};

use crate::models::{NudgeState, QuotaWindow, RawQuotaWindow, UrgencyTag, WindowKind};

/// Evaluate a raw quota window at `now`, computing remaining capacity,
/// live countdown, burn rate required, urgency score (0..=100), and status tag.
pub fn evaluate_window(
    raw: &RawQuotaWindow,
    now: DateTime<Utc>,
    nudges: &NudgeState,
) -> QuotaWindow {
    let used = raw.used_percent.clamp(0.0, 100.0);
    let remaining = (100.0 - used).clamp(0.0, 100.0);

    let seconds_until_reset = raw.resets_at.map(|ts| (ts - now).num_seconds().max(0));

    // A window with no active reset timestamp (or 0% used and no timer) is in standby.
    let is_standby = raw.resets_at.is_none();

    let (urgency_score, urgency_tag, required_burn_pct_per_hour) =
        compute_urgency(raw.window_kind, raw.window_minutes, remaining, seconds_until_reset);

    let snoozed_until = nudges
        .snoozed_until
        .get(&raw.id)
        .copied()
        .filter(|until| *until > now);

    let dismissed_for_cycle = match (raw.resets_at, nudges.dismissed_cycles.get(&raw.id)) {
        (Some(resets_at), Some(dismissed_iso)) => dismissed_iso == &resets_at.to_rfc3339(),
        _ => false,
    };

    QuotaWindow {
        id: raw.id.clone(),
        provider: raw.provider.clone(),
        provider_label: raw.provider_label.clone(),
        window_label: raw.window_label.clone(),
        window_kind: raw.window_kind,
        window_minutes: raw.window_minutes,
        used_percent: round1(used),
        remaining_percent: round1(remaining),
        resets_at: raw.resets_at,
        reset_description: raw.reset_description.clone(),
        updated_at: raw.updated_at,
        source_kind: raw.source_kind.clone(),
        seconds_until_reset,
        required_burn_pct_per_hour,
        urgency_score,
        urgency_tag,
        is_standby,
        snoozed_until,
        dismissed_for_cycle,
    }
}

fn compute_urgency(
    kind: WindowKind,
    window_minutes: u32,
    remaining_pct: f64,
    seconds_until_reset: Option<i64>,
) -> (u32, UrgencyTag, Option<f64>) {
    let Some(secs) = seconds_until_reset else {
        return (0, UrgencyTag::Safe, None);
    };

    if remaining_pct <= 0.5 || secs <= 0 {
        return (0, UrgencyTag::Safe, Some(0.0));
    }

    let hours_left = (secs as f64) / 3600.0;
    let mins_left = (secs as f64) / 60.0;
    let required_burn = round1(remaining_pct / hours_left.max(1.0 / 60.0));

    let total_mins = (window_minutes.max(60)) as f64;
    let elapsed_ratio = (1.0 - (mins_left / total_mins)).clamp(0.0, 1.0);
    let waste_fraction = (remaining_pct / 100.0).clamp(0.0, 1.0);

    let (tag, raw_score) = match kind {
        WindowKind::FiveHour => {
            let prox = elapsed_ratio.powf(1.25);
            let base = waste_fraction * (0.15 + 0.85 * prox) * 100.0;

            let is_expiring = (remaining_pct > 50.0 && mins_left <= 90.0)
                || (remaining_pct >= 30.0 && mins_left <= 45.0)
                || (remaining_pct >= 20.0 && mins_left <= 20.0);

            let is_use_it = !is_expiring
                && ((remaining_pct >= 35.0 && mins_left <= 180.0)
                    || (remaining_pct >= 20.0 && mins_left <= 90.0));

            if is_expiring {
                let urgency_boost = ((90.0 - mins_left.min(90.0)) / 90.0) * 20.0;
                let score = (70.0 + waste_fraction * 15.0 + urgency_boost).clamp(70.0, 100.0);
                (UrgencyTag::Expiring, score)
            } else if is_use_it {
                let score = (36.0 + base * 0.45).clamp(35.0, 69.0);
                (UrgencyTag::UseIt, score)
            } else {
                (UrgencyTag::Safe, base.clamp(1.0, 34.0))
            }
        }
        WindowKind::Weekly => {
            let prox = elapsed_ratio.powf(1.55);
            let base = waste_fraction * (0.12 + 0.88 * prox) * 100.0;

            let is_expiring = (remaining_pct > 30.0 && hours_left <= 24.0)
                || (remaining_pct >= 15.0 && hours_left <= 6.0);

            let is_use_it = !is_expiring
                && ((remaining_pct >= 25.0 && hours_left <= 72.0)
                    || (remaining_pct >= 15.0 && hours_left <= 36.0));

            if is_expiring {
                let urgency_boost = ((24.0 - hours_left.min(24.0)) / 24.0) * 20.0;
                let score = (70.0 + waste_fraction * 15.0 + urgency_boost).clamp(70.0, 100.0);
                (UrgencyTag::Expiring, score)
            } else if is_use_it {
                let score = (36.0 + base * 0.45).clamp(35.0, 69.0);
                (UrgencyTag::UseIt, score)
            } else {
                (UrgencyTag::Safe, base.clamp(1.0, 34.0))
            }
        }
    };

    (raw_score.round() as u32, tag, Some(required_burn))
}

/// Sort windows by Waste Risk (Urgency Score descending), never alphabetically.
pub fn sort_by_waste_risk(windows: &mut [QuotaWindow]) {
    windows.sort_by(|a, b| {
        b.urgency_score
            .cmp(&a.urgency_score)
            .then_with(|| match (a.seconds_until_reset, b.seconds_until_reset) {
                (Some(sa), Some(sb)) => sa.cmp(&sb),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => std::cmp::Ordering::Equal,
            })
            .then_with(|| {
                b.remaining_percent
                    .partial_cmp(&a.remaining_percent)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
    });
}

/// Compact human-readable countdown for menu bar (e.g. `58m`, `1h 19m`, `6d 4h`).
pub fn format_compact_countdown(seconds: Option<i64>) -> String {
    let Some(secs) = seconds else {
        return "IDLE".to_string();
    };
    if secs <= 0 {
        return "0m".to_string();
    }
    let total_mins = (secs + 59) / 60;
    let days = total_mins / (60 * 24);
    let hours = (total_mins % (60 * 24)) / 60;
    let mins = total_mins % 60;

    if days > 0 {
        format!("{days}d {hours}h")
    } else if hours > 0 {
        if mins > 0 {
            format!("{hours}h {mins}m")
        } else {
            format!("{hours}h")
        }
    } else {
        format!("{mins}m")
    }
}

/// Format macOS menu bar title for the single most urgent window, e.g. `! CODEX 5H 41% • 18m`.
pub fn format_tray_title(most_urgent: Option<&QuotaWindow>) -> String {
    let Some(w) = most_urgent else {
        return "BURNRATE".to_string();
    };
    let name = short_provider_code(&w.provider);
    let kind = w.window_kind.short_label();
    let pct = w.remaining_percent.round() as u32;
    let cd = format_compact_countdown(w.seconds_until_reset);
    let prefix = match w.urgency_tag {
        UrgencyTag::Expiring => "! ",
        UrgencyTag::UseIt | UrgencyTag::Safe => "",
    };
    format!("{prefix}{name} {kind} {pct}% • {cd}")
}

pub fn short_provider_code(provider: &str) -> String {
    match provider.to_ascii_lowercase().as_str() {
        "antigravity" => "AGY".to_string(),
        "openrouter" => "OR".to_string(),
        other => other.to_ascii_uppercase(),
    }
}

fn round1(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;

    fn sample_window(
        id: &str,
        kind: WindowKind,
        window_minutes: u32,
        used_percent: f64,
        resets_in_mins: Option<i64>,
        now: DateTime<Utc>,
    ) -> RawQuotaWindow {
        RawQuotaWindow {
            id: id.to_string(),
            provider: "claude".to_string(),
            provider_label: "Claude".to_string(),
            window_label: if kind == WindowKind::FiveHour {
                "5-Hour".to_string()
            } else {
                "Weekly".to_string()
            },
            window_kind: kind,
            window_minutes,
            used_percent,
            resets_at: resets_in_mins.map(|m| now + Duration::minutes(m)),
            reset_description: None,
            updated_at: Some(now),
            source_kind: "test".to_string(),
        }
    }

    #[test]
    fn five_hour_over_50_pct_under_90m_is_expiring() {
        let now = Utc::now();
        let raw = sample_window("a", WindowKind::FiveHour, 300, 32.0, Some(58), now);
        let eval = evaluate_window(&raw, now, &NudgeState::default());
        assert_eq!(eval.urgency_tag, UrgencyTag::Expiring);
        assert!(eval.urgency_score >= 70);
        assert_eq!(format_tray_title(Some(&eval)), "! CLAUDE 5H 68% • 58m");
    }

    #[test]
    fn weekly_over_30_pct_under_24h_is_expiring() {
        let now = Utc::now();
        let raw = sample_window("b", WindowKind::Weekly, 10080, 27.0, Some(79), now);
        let eval = evaluate_window(&raw, now, &NudgeState::default());
        assert_eq!(eval.urgency_tag, UrgencyTag::Expiring);
        assert!(eval.urgency_score >= 90);
    }

    #[test]
    fn standby_window_without_reset_time_is_safe_zero() {
        let now = Utc::now();
        let raw = sample_window("c", WindowKind::FiveHour, 300, 0.0, None, now);
        let eval = evaluate_window(&raw, now, &NudgeState::default());
        assert_eq!(eval.urgency_tag, UrgencyTag::Safe);
        assert_eq!(eval.urgency_score, 0);
        assert!(eval.is_standby);
    }

    #[test]
    fn sort_orders_by_waste_risk_not_alphabetically() {
        let now = Utc::now();
        let safe = evaluate_window(
            &sample_window("alpha", WindowKind::Weekly, 10080, 10.0, Some(6 * 24 * 60), now),
            now,
            &NudgeState::default(),
        );
        let expiring = evaluate_window(
            &sample_window("zeta", WindowKind::FiveHour, 300, 24.0, Some(38), now),
            now,
            &NudgeState::default(),
        );
        let mut list = vec![safe, expiring];
        sort_by_waste_risk(&mut list);
        assert_eq!(list[0].id, "zeta");
        assert_eq!(list[1].id, "alpha");
    }
}
