use chrono::{DateTime, Duration, Utc};
use serde::Deserialize;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::models::{
    CreditBalance, CustomModelsFile, CycleHistoryEntry, RawQuotaWindow, WindowKind,
};

/// Known macOS Group Container locations where CodexBar writes its local widget snapshot.
const CODEXBAR_GROUP_CONTAINERS: &[&str] = &[
    "Library/Group Containers/Y5PE65HELJ.com.steipete.codexbar/widget-snapshot.json",
    "Library/Group Containers/group.com.steipete.codexbar/widget-snapshot.json",
];

const CODEXBAR_HISTORY_DIR: &str = "Library/Application Support/com.steipete.codexbar/history";

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WidgetSnapshotFile {
    generated_at: Option<DateTime<Utc>>,
    #[serde(default)]
    entries: Vec<WidgetEntry>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WidgetEntry {
    provider: String,
    updated_at: Option<DateTime<Utc>>,
    primary: Option<WidgetWindow>,
    secondary: Option<WidgetWindow>,
    balance_text: Option<String>,
    #[serde(default)]
    usage_rows: Vec<WidgetUsageRow>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WidgetWindow {
    used_percent: f64,
    window_minutes: Option<u32>,
    resets_at: Option<DateTime<Utc>>,
    reset_description: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WidgetUsageRow {
    id: String,
    title: String,
    percent_left: Option<f64>,
    window: Option<WidgetWindow>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CodexbarHistoryFile {
    #[serde(default)]
    accounts: HashMap<String, Vec<CodexbarHistorySeries>>,
    #[serde(default)]
    unscoped: Vec<CodexbarHistorySeries>,
    preferred_account_key: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CodexbarHistorySeries {
    name: String,
    window_minutes: Option<u32>,
    #[serde(default)]
    entries: Vec<CodexbarHistoryPoint>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CodexbarHistoryPoint {
    captured_at: DateTime<Utc>,
    resets_at: Option<DateTime<Utc>>,
    used_percent: f64,
}

#[derive(Debug)]
pub struct CodexbarReadResult {
    pub snapshot_path: PathBuf,
    pub generated_at: Option<DateTime<Utc>>,
    pub windows: Vec<RawQuotaWindow>,
    pub credits: Vec<CreditBalance>,
}

/// Locate the freshest readable CodexBar `widget-snapshot.json` on disk (strictly read-only).
pub fn find_codexbar_snapshot_path() -> Option<PathBuf> {
    let home = dirs::home_dir()?;
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;

    for rel in CODEXBAR_GROUP_CONTAINERS {
        let candidate = home.join(rel);
        if let Ok(meta) = fs::metadata(&candidate) {
            if meta.is_file() {
                let mtime = meta.modified().unwrap_or(std::time::SystemTime::UNIX_EPOCH);
                match &best {
                    Some((prev_time, _)) if mtime <= *prev_time => {}
                    _ => best = Some((mtime, candidate)),
                }
            }
        }
    }

    best.map(|(_, p)| p)
}

/// Directories to watch for live local CodexBar updates.
pub fn codexbar_watch_dirs() -> Vec<PathBuf> {
    let Some(home) = dirs::home_dir() else {
        return Vec::new();
    };
    let mut dirs_to_watch: Vec<PathBuf> = CODEXBAR_GROUP_CONTAINERS
        .iter()
        .filter_map(|rel| home.join(rel).parent().map(Path::to_path_buf))
        .filter(|dir| dir.is_dir())
        .collect();

    let history_dir = home.join(CODEXBAR_HISTORY_DIR);
    if history_dir.is_dir() {
        dirs_to_watch.push(history_dir);
    }
    dirs_to_watch
}

/// Read live CodexBar usage windows from local storage (zero network calls).
/// Prefers `widget-snapshot.json` if readable; transparently falls back to
/// `~/Library/Application Support/com.steipete.codexbar/history/*.json` when macOS
/// restricts Group Container access for GUI bundles.
pub fn read_codexbar_snapshot() -> Result<Option<CodexbarReadResult>, String> {
    if let Some(path) = find_codexbar_snapshot_path() {
        if let Ok(text) = fs::read_to_string(&path) {
            if let Ok(parsed) = serde_json::from_str::<WidgetSnapshotFile>(&text) {
                return Ok(Some(parse_widget_snapshot(path, parsed)));
            }
        }
    }

    // Fallback: read the latest live point from CodexBar's Application Support history files,
    // which CodexBar updates every minute and macOS allows reading without Group Container TCC.
    read_live_from_codexbar_history(Utc::now())
}

fn parse_widget_snapshot(path: PathBuf, parsed: WidgetSnapshotFile) -> CodexbarReadResult {
    let mut windows = Vec::new();
    let mut credits = Vec::new();

    for entry in parsed.entries {
        let provider_key = entry.provider.trim().to_ascii_lowercase();
        let provider_label = format_provider_label(&provider_key);

        if let Some(balance) = entry.balance_text.filter(|b| !b.trim().is_empty()) {
            credits.push(CreditBalance {
                provider: provider_key.clone(),
                provider_label: provider_label.clone(),
                balance_text: balance,
                updated_at: entry.updated_at,
            });
        }

        if !entry.usage_rows.is_empty() {
            for row in &entry.usage_rows {
                let fallback_window = match row.id.as_str() {
                    "primary" | "session" => entry.primary.as_ref(),
                    "secondary" | "weekly" => entry.secondary.as_ref(),
                    _ => None,
                };
                let win = row.window.as_ref().or(fallback_window);

                let window_minutes = win
                    .and_then(|w| w.window_minutes)
                    .unwrap_or_else(|| infer_window_minutes(&row.id, &row.title));

                let used_percent = win
                    .map(|w| w.used_percent)
                    .or_else(|| row.percent_left.map(|left| (100.0 - left).clamp(0.0, 100.0)))
                    .unwrap_or(0.0);

                let id = format!("{}:{}", provider_key, row.id);
                let window_kind = WindowKind::from_minutes(window_minutes);

                windows.push(RawQuotaWindow {
                    id,
                    provider: provider_key.clone(),
                    provider_label: provider_label.clone(),
                    window_label: clean_window_label(&row.title, window_kind),
                    window_kind,
                    window_minutes,
                    used_percent,
                    resets_at: win.and_then(|w| w.resets_at),
                    reset_description: win.and_then(|w| w.reset_description.clone()),
                    updated_at: entry.updated_at,
                    source_kind: "codexbar".to_string(),
                });
            }
        } else {
            // Fallback when a provider only populates top-level primary/secondary windows.
            if let Some(primary) = &entry.primary {
                let mins = primary.window_minutes.unwrap_or(300);
                let kind = WindowKind::from_minutes(mins);
                windows.push(RawQuotaWindow {
                    id: format!("{provider_key}:primary"),
                    provider: provider_key.clone(),
                    provider_label: provider_label.clone(),
                    window_label: clean_window_label("Session", kind),
                    window_kind: kind,
                    window_minutes: mins,
                    used_percent: primary.used_percent,
                    resets_at: primary.resets_at,
                    reset_description: primary.reset_description.clone(),
                    updated_at: entry.updated_at,
                    source_kind: "codexbar".to_string(),
                });
            }
            if let Some(secondary) = &entry.secondary {
                let mins = secondary.window_minutes.unwrap_or(10080);
                let kind = WindowKind::from_minutes(mins);
                windows.push(RawQuotaWindow {
                    id: format!("{provider_key}:secondary"),
                    provider: provider_key.clone(),
                    provider_label: provider_label.clone(),
                    window_label: clean_window_label("Weekly", kind),
                    window_kind: kind,
                    window_minutes: mins,
                    used_percent: secondary.used_percent,
                    resets_at: secondary.resets_at,
                    reset_description: secondary.reset_description.clone(),
                    updated_at: entry.updated_at,
                    source_kind: "codexbar".to_string(),
                });
            }
        }
    }

    CodexbarReadResult {
        snapshot_path: path,
        generated_at: parsed.generated_at,
        windows,
        credits,
    }
}

/// Read the latest live quota state for each provider from CodexBar's
/// `~/Library/Application Support/com.steipete.codexbar/history/*.json` files.
pub fn read_live_from_codexbar_history(now: DateTime<Utc>) -> Result<Option<CodexbarReadResult>, String> {
    let Some(home) = dirs::home_dir() else {
        return Ok(None);
    };
    let history_dir = home.join(CODEXBAR_HISTORY_DIR);
    if !history_dir.is_dir() {
        return Ok(None);
    }

    let entries = fs::read_dir(&history_dir)
        .map_err(|e| format!("Failed reading CodexBar history dir: {e}"))?;

    let mut windows = Vec::new();
    let mut latest_captured: Option<DateTime<Utc>> = None;
    let stale_cutoff = now - Duration::days(14);

    for dir_entry in entries.flatten() {
        let path = dir_entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let Some(provider_stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let provider_key = provider_stem.to_ascii_lowercase();
        let provider_label = format_provider_label(&provider_key);

        let Ok(raw_text) = fs::read_to_string(&path) else {
            continue;
        };
        let Ok(file) = serde_json::from_str::<CodexbarHistoryFile>(&raw_text) else {
            continue;
        };

        let mut all_series: Vec<&CodexbarHistorySeries> = Vec::new();
        if let Some(pref) = &file.preferred_account_key {
            if let Some(series) = file.accounts.get(pref) {
                all_series.extend(series.iter());
            }
        } else if let Some(series) = file.accounts.values().next() {
            all_series.extend(series.iter());
        }
        all_series.extend(file.unscoped.iter());

        for series in all_series {
            let Some(last) = series.entries.iter().max_by_key(|pt| pt.captured_at) else {
                continue;
            };
            // Skip discontinued / ancient series (e.g. legacy Opus bucket last seen months ago).
            if last.captured_at < stale_cutoff {
                continue;
            }
            // Skip inactive secondary Antigravity sub-buckets that have no reset timer and 0% used.
            let lower_name = series.name.to_ascii_lowercase();
            if lower_name != "session"
                && lower_name != "weekly"
                && last.resets_at.is_none()
                && last.used_percent <= 0.01
            {
                continue;
            }

            let mins = series
                .window_minutes
                .unwrap_or_else(|| infer_window_minutes(&series.name, &series.name));
            let kind = WindowKind::from_minutes(mins);

            let window_label = if provider_key == "antigravity" {
                match kind {
                    WindowKind::FiveHour => "Gemini 5-hour".to_string(),
                    WindowKind::Weekly => "Gemini weekly".to_string(),
                }
            } else {
                clean_window_label(&series.name, kind)
            };

            // If a recorded resetsAt already elapsed in the past, treat as awaiting next tick.
            let active_resets_at = last.resets_at.filter(|ts| *ts > now - Duration::minutes(2));

            latest_captured = Some(match latest_captured {
                Some(prev) if prev > last.captured_at => prev,
                _ => last.captured_at,
            });

            windows.push(RawQuotaWindow {
                id: format!("{provider_key}:{}", series.name),
                provider: provider_key.clone(),
                provider_label: provider_label.clone(),
                window_label,
                window_kind: kind,
                window_minutes: mins,
                used_percent: last.used_percent.clamp(0.0, 100.0),
                resets_at: active_resets_at,
                reset_description: None,
                updated_at: Some(last.captured_at),
                source_kind: "codexbar".to_string(),
            });
        }
    }

    if windows.is_empty() {
        return Ok(None);
    }

    Ok(Some(CodexbarReadResult {
        snapshot_path: history_dir,
        generated_at: latest_captured,
        windows,
        credits: Vec::new(),
    }))
}

/// Extract completed past reset cycles from CodexBar's local read-only history JSON files.
pub fn read_codexbar_completed_cycles(now: DateTime<Utc>) -> Vec<CycleHistoryEntry> {
    let Some(home) = dirs::home_dir() else {
        return Vec::new();
    };
    let history_dir = home.join(CODEXBAR_HISTORY_DIR);
    let Ok(entries) = fs::read_dir(&history_dir) else {
        return Vec::new();
    };

    let mut out = Vec::new();

    for dir_entry in entries.flatten() {
        let path = dir_entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let Some(provider_stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let provider_key = provider_stem.to_ascii_lowercase();
        let provider_label = format_provider_label(&provider_key);

        let Ok(raw_text) = fs::read_to_string(&path) else {
            continue;
        };
        let Ok(file) = serde_json::from_str::<CodexbarHistoryFile>(&raw_text) else {
            continue;
        };

        let mut all_series: Vec<&CodexbarHistorySeries> = Vec::new();
        if let Some(pref) = &file.preferred_account_key {
            if let Some(series) = file.accounts.get(pref) {
                all_series.extend(series.iter());
            }
        } else if let Some(series) = file.accounts.values().next() {
            all_series.extend(series.iter());
        }
        all_series.extend(file.unscoped.iter());

        for series in all_series {
            let mins = series
                .window_minutes
                .unwrap_or_else(|| infer_window_minutes(&series.name, &series.name));
            let kind = WindowKind::from_minutes(mins);
            let window_label = clean_window_label(&series.name, kind);

            // Filter out sliding idle placeholders (for both 5h and weekly windows where
            // Codex/Antigravity emit `resetsAt ≈ capturedAt + full_window` every hour while idle).
            let mut raw_pts: Vec<(DateTime<Utc>, DateTime<Utc>, f64)> = Vec::new();
            for pt in &series.entries {
                let Some(resets_at) = pt.resets_at else {
                    continue;
                };
                let delta_mins = (resets_at - pt.captured_at).num_minutes();
                if pt.used_percent <= 1.5 && delta_mins >= i64::from(mins) - 5 {
                    continue;
                }
                // Only record cycles that have already reset before `now`.
                if resets_at > now - Duration::minutes(2) {
                    continue;
                }
                raw_pts.push((resets_at, pt.captured_at, pt.used_percent.clamp(0.0, 100.0)));
            }

            // Collapse points belonging to the same reset cycle (within 30m reset jitter,
            // e.g. 16:59Z vs 17:00Z), keeping the final reading captured closest to reset.
            raw_pts.sort_by_key(|(resets_at, _, _)| *resets_at);
            let mut merged: Vec<(DateTime<Utc>, DateTime<Utc>, f64)> = Vec::new();
            for (resets_at, captured_at, used) in raw_pts {
                if let Some(last) = merged.last_mut() {
                    if (resets_at - last.0).num_seconds().abs() <= 1800 {
                        if captured_at >= last.1 {
                            *last = (resets_at, captured_at, used);
                        }
                        continue;
                    }
                }
                merged.push((resets_at, captured_at, used));
            }

            for (resets_at, captured_at, used) in merged {
                let burned = (used * 10.0).round() / 10.0;
                let expired = ((100.0 - burned) * 10.0).round() / 10.0;
                let bucket_key = resets_at.timestamp() / 1800;
                out.push(CycleHistoryEntry {
                    id: format!("cb:{provider_key}:{}:{bucket_key}", series.name),
                    provider: provider_key.clone(),
                    provider_label: provider_label.clone(),
                    window_label: window_label.clone(),
                    window_kind: kind,
                    resets_at,
                    burned_percent: burned,
                    expired_unused_percent: expired,
                    source: "codexbar-history".to_string(),
                    recorded_at: captured_at,
                });
            }
        }
    }

    out.sort_by(|a, b| b.resets_at.cmp(&a.resets_at));
    out
}

/// Raw chronological history sample for a single provider's window kind,
/// used by the Pacer engine to empirically calibrate personal burn velocity
/// (`%/active-hr`) and 5H-to-7D coupling ratio.
#[derive(Debug, Clone)]
pub struct HistorySamplePoint {
    pub captured_at: DateTime<Utc>,
    pub resets_at: Option<DateTime<Utc>>,
    pub used_percent: f64,
}

#[derive(Debug, Clone)]
pub struct ProviderHistorySeries {
    pub provider: String,
    pub window_kind: WindowKind,
    pub points: Vec<HistorySamplePoint>,
}

/// Read raw chronological history series from CodexBar's local read-only history JSON files.
pub fn read_codexbar_history_series() -> Vec<ProviderHistorySeries> {
    let Some(home) = dirs::home_dir() else {
        return Vec::new();
    };
    let history_dir = home.join(CODEXBAR_HISTORY_DIR);
    let Ok(entries) = fs::read_dir(&history_dir) else {
        return Vec::new();
    };

    let mut out = Vec::new();

    for dir_entry in entries.flatten() {
        let path = dir_entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let Some(provider_stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let provider_key = provider_stem.to_ascii_lowercase();

        let Ok(raw_text) = fs::read_to_string(&path) else {
            continue;
        };
        let Ok(file) = serde_json::from_str::<CodexbarHistoryFile>(&raw_text) else {
            continue;
        };

        let mut all_series: Vec<&CodexbarHistorySeries> = Vec::new();
        if let Some(pref) = &file.preferred_account_key {
            if let Some(series) = file.accounts.get(pref) {
                all_series.extend(series.iter());
            }
        } else if let Some(series) = file.accounts.values().next() {
            all_series.extend(series.iter());
        }
        all_series.extend(file.unscoped.iter());

        for series in all_series {
            if series.entries.len() < 2 {
                continue;
            }
            let mins = series
                .window_minutes
                .unwrap_or_else(|| infer_window_minutes(&series.name, &series.name));
            let kind = WindowKind::from_minutes(mins);

            let mut points: Vec<HistorySamplePoint> = series
                .entries
                .iter()
                .map(|pt| HistorySamplePoint {
                    captured_at: pt.captured_at,
                    resets_at: pt.resets_at,
                    used_percent: pt.used_percent.clamp(0.0, 100.0),
                })
                .collect();
            points.sort_by_key(|p| p.captured_at);

            out.push(ProviderHistorySeries {
                provider: provider_key.clone(),
                window_kind: kind,
                points,
            });
        }
    }

    out
}

/// Parse user-managed `~/.config/burnrate/models.json`.
pub fn parse_custom_models(file: &CustomModelsFile, now: DateTime<Utc>) -> Vec<RawQuotaWindow> {
    file.models
        .iter()
        .enumerate()
        .map(|(idx, m)| {
            let provider = m.provider.trim().to_ascii_lowercase();
            let kind = WindowKind::from_minutes(m.window_minutes);
            let id = m.id.clone().unwrap_or_else(|| {
                format!(
                    "custom:{provider}:{}:{idx}",
                    m.window_label.to_ascii_lowercase().replace(' ', "-")
                )
            });
            RawQuotaWindow {
                id,
                provider_label: format_provider_label(&provider),
                provider,
                window_label: m.window_label.clone(),
                window_kind: kind,
                window_minutes: m.window_minutes,
                used_percent: m.used_percent.clamp(0.0, 100.0),
                resets_at: m.resets_at,
                reset_description: None,
                updated_at: Some(now),
                source_kind: "custom".to_string(),
            }
        })
        .collect()
}

/// Deterministic, realistic mock dataset so every urgency state (EXPIRING / USE IT / SAFE)
/// can be verified and demoed offline on demand.
pub fn generate_mock_windows(now: DateTime<Utc>) -> Vec<RawQuotaWindow> {
    vec![
        RawQuotaWindow {
            id: "mock:claude:5h".to_string(),
            provider: "claude".to_string(),
            provider_label: "Claude".to_string(),
            window_label: "5-Hour Session".to_string(),
            window_kind: WindowKind::FiveHour,
            window_minutes: 300,
            used_percent: 32.0,
            resets_at: Some(now + Duration::minutes(52)),
            reset_description: Some("in 52m".to_string()),
            updated_at: Some(now),
            source_kind: "mock".to_string(),
        },
        RawQuotaWindow {
            id: "mock:codex:weekly".to_string(),
            provider: "codex".to_string(),
            provider_label: "Codex".to_string(),
            window_label: "Weekly Cap".to_string(),
            window_kind: WindowKind::Weekly,
            window_minutes: 10080,
            used_percent: 44.0,
            resets_at: Some(now + Duration::hours(14) + Duration::minutes(20)),
            reset_description: Some("in 14h 20m".to_string()),
            updated_at: Some(now),
            source_kind: "mock".to_string(),
        },
        RawQuotaWindow {
            id: "mock:gemini:5h".to_string(),
            provider: "gemini".to_string(),
            provider_label: "Gemini".to_string(),
            window_label: "5-Hour Session".to_string(),
            window_kind: WindowKind::FiveHour,
            window_minutes: 300,
            used_percent: 58.0,
            resets_at: Some(now + Duration::hours(2) + Duration::minutes(15)),
            reset_description: Some("in 2h 15m".to_string()),
            updated_at: Some(now),
            source_kind: "mock".to_string(),
        },
        RawQuotaWindow {
            id: "mock:codex:5h".to_string(),
            provider: "codex".to_string(),
            provider_label: "Codex".to_string(),
            window_label: "5-Hour Session".to_string(),
            window_kind: WindowKind::FiveHour,
            window_minutes: 300,
            used_percent: 84.0,
            resets_at: Some(now + Duration::hours(3) + Duration::minutes(40)),
            reset_description: Some("in 3h 40m".to_string()),
            updated_at: Some(now),
            source_kind: "mock".to_string(),
        },
        RawQuotaWindow {
            id: "mock:claude:weekly".to_string(),
            provider: "claude".to_string(),
            provider_label: "Claude".to_string(),
            window_label: "Weekly Cap".to_string(),
            window_kind: WindowKind::Weekly,
            window_minutes: 10080,
            used_percent: 22.0,
            resets_at: Some(now + Duration::days(5) + Duration::hours(4)),
            reset_description: Some("in 5d 4h".to_string()),
            updated_at: Some(now),
            source_kind: "mock".to_string(),
        },
    ]
}

pub fn format_provider_label(provider: &str) -> String {
    match provider.to_ascii_lowercase().as_str() {
        "claude" => "Claude".to_string(),
        "codex" => "Codex".to_string(),
        "antigravity" => "Antigravity".to_string(),
        "gemini" => "Gemini".to_string(),
        "cursor" => "Cursor".to_string(),
        "openrouter" => "OpenRouter".to_string(),
        "copilot" => "Copilot".to_string(),
        "warp" => "Warp".to_string(),
        other => {
            let mut chars = other.chars();
            match chars.next() {
                None => "Model".to_string(),
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
            }
        }
    }
}

fn infer_window_minutes(id: &str, title: &str) -> u32 {
    let combined = format!("{id} {title}").to_ascii_lowercase();
    if combined.contains("week") || combined.contains("7d") || combined.contains("secondary") {
        10080
    } else {
        300
    }
}

fn clean_window_label(title: &str, kind: WindowKind) -> String {
    let trimmed = title.trim();
    if trimmed.is_empty() {
        return match kind {
            WindowKind::FiveHour => "5-Hour".to_string(),
            WindowKind::Weekly => "Weekly".to_string(),
        };
    }
    match trimmed.to_ascii_lowercase().as_str() {
        "session" | "primary" => "5-Hour Session".to_string(),
        "weekly" | "secondary" => "Weekly Limit".to_string(),
        _ => trimmed.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_real_codexbar_snapshot_shape_without_duplicates() {
        let sample = r#"{
          "generatedAt": "2026-12-20T23:21:58Z",
          "entries": [
            {
              "provider": "codex",
              "primary": {"resetsAt": "2026-12-21T00:00:47Z", "usedPercent": 24, "windowMinutes": 300},
              "secondary": {"resetsAt": "2026-12-26T23:28:38Z", "usedPercent": 10, "windowMinutes": 10080},
              "usageRows": [
                {"id": "session", "percentLeft": 76, "title": "Session", "window": {"resetsAt": "2026-12-21T00:00:47Z", "usedPercent": 24, "windowMinutes": 300}},
                {"id": "weekly", "percentLeft": 90, "title": "Weekly", "window": {"resetsAt": "2026-12-26T23:28:38Z", "usedPercent": 10, "windowMinutes": 10080}}
              ]
            },
            {
              "provider": "claude",
              "primary": {"usedPercent": 0, "windowMinutes": 300},
              "secondary": {"resetsAt": "2026-12-27T17:00:00Z", "usedPercent": 0, "windowMinutes": 10080},
              "usageRows": [
                {"id": "primary", "percentLeft": 100, "title": "Session"},
                {"id": "secondary", "percentLeft": 100, "title": "Weekly"}
              ]
            },
            {
              "provider": "openrouter",
              "balanceText": "$34.03",
              "usageRows": []
            }
          ]
        }"#;

        let parsed: WidgetSnapshotFile = serde_json::from_str(sample).expect("valid snapshot JSON");
        assert_eq!(parsed.entries.len(), 3);
        assert_eq!(parsed.entries[0].usage_rows.len(), 2);
        assert_eq!(parsed.entries[1].secondary.as_ref().unwrap().window_minutes, Some(10080));
        assert_eq!(parsed.entries[2].balance_text.as_deref(), Some("$34.03"));
    }

    #[test]
    fn reads_local_codexbar_snapshot_if_present() {
        // Smoke test that read_codexbar_snapshot never errors on this machine.
        let res = read_codexbar_snapshot();
        assert!(res.is_ok(), "unexpected error: {:?}", res.err());
        if let Ok(Some(snap)) = res {
            assert!(!snap.windows.is_empty(), "expected live CodexBar windows");
        }
    }
}
