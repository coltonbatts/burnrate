use chrono::{DateTime, Duration, Utc};
use serde::{de::DeserializeOwned, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::models::{
    AppConfig, AppError, CustomModelEntry, CustomModelsFile, CycleHistoryEntry, LastSeenWindow,
    NudgeState, QuotaWindow,
};

pub const MAX_HISTORY_ENTRIES: usize = 200;

/// Root local config directory: `~/.config/burnrate`.
pub fn config_dir() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".config")
        .join("burnrate")
}

pub fn config_file_path() -> PathBuf {
    config_dir().join("config.json")
}

pub fn history_file_path() -> PathBuf {
    config_dir().join("history.json")
}

pub fn nudges_file_path() -> PathBuf {
    config_dir().join("nudges.json")
}

pub fn last_seen_file_path() -> PathBuf {
    config_dir().join("last_seen.json")
}

pub fn custom_models_file_path() -> PathBuf {
    config_dir().join("models.json")
}

pub fn snapshot_file_path() -> PathBuf {
    config_dir().join("snapshot.json")
}

pub fn status_markdown_file_path() -> PathBuf {
    config_dir().join("status.md")
}

pub fn ensure_config_dir() -> Result<PathBuf, AppError> {
    let dir = config_dir();
    if !dir.exists() {
        fs::create_dir_all(&dir)?;
    }
    Ok(dir)
}

fn read_json_or_default<T: DeserializeOwned + Default>(path: &Path) -> T {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str::<T>(&s).ok())
        .unwrap_or_default()
}

fn write_text_atomic(path: &Path, content: &str) -> Result<(), AppError> {
    if let Some(parent) = path.parent() {
        if !parent.exists() {
            fs::create_dir_all(parent)?;
        }
    }
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("file");
    let tmp = path.with_file_name(format!(".{file_name}.{}.tmp", std::process::id()));
    fs::write(&tmp, content)?;
    fs::rename(&tmp, path)?;
    Ok(())
}

fn write_json_atomic<T: Serialize>(path: &Path, value: &T) -> Result<(), AppError> {
    let serialized = serde_json::to_string_pretty(value)?;
    write_text_atomic(path, &serialized)
}

/// Atomically persist the versioned agent JSON snapshot (`snapshot.json`)
/// and concise Markdown brief (`status.md`) to `~/.config/burnrate/`.
pub fn save_agent_exports<T: Serialize>(report: &T, markdown: &str) -> Result<(), AppError> {
    write_json_atomic(&snapshot_file_path(), report)?;
    write_text_atomic(&status_markdown_file_path(), markdown)?;
    Ok(())
}

pub fn load_config() -> AppConfig {
    read_json_or_default(&config_file_path())
}

pub fn save_config(config: &AppConfig) -> Result<(), AppError> {
    write_json_atomic(&config_file_path(), config)
}

pub fn load_nudges() -> NudgeState {
    read_json_or_default(&nudges_file_path())
}

pub fn save_nudges(nudges: &NudgeState) -> Result<(), AppError> {
    write_json_atomic(&nudges_file_path(), nudges)
}

pub fn load_history() -> Vec<CycleHistoryEntry> {
    read_json_or_default(&history_file_path())
}

pub fn save_history(entries: &[CycleHistoryEntry]) -> Result<(), AppError> {
    write_json_atomic(&history_file_path(), &entries)
}

pub fn load_last_seen() -> HashMap<String, LastSeenWindow> {
    read_json_or_default(&last_seen_file_path())
}

pub fn save_last_seen(map: &HashMap<String, LastSeenWindow>) -> Result<(), AppError> {
    write_json_atomic(&last_seen_file_path(), map)
}

pub fn load_custom_models() -> Result<Option<CustomModelsFile>, AppError> {
    let path = custom_models_file_path();
    if !path.is_file() {
        return Ok(None);
    }
    let raw = fs::read_to_string(&path)?;
    let parsed: CustomModelsFile = serde_json::from_str(&raw)?;
    Ok(Some(parsed))
}

pub fn load_custom_models_raw_or_template() -> String {
    let path = custom_models_file_path();
    if let Ok(text) = fs::read_to_string(&path) {
        if !text.trim().is_empty() {
            return text;
        }
    }
    let now = Utc::now();
    let template = CustomModelsFile {
        models: vec![
            CustomModelEntry {
                id: Some("custom:claude:5h".to_string()),
                provider: "claude".to_string(),
                window_label: "5-Hour Session".to_string(),
                window_minutes: 300,
                used_percent: 32.0,
                resets_at: Some(now + Duration::minutes(58)),
            },
            CustomModelEntry {
                id: Some("custom:codex:weekly".to_string()),
                provider: "codex".to_string(),
                window_label: "Weekly Limit".to_string(),
                window_minutes: 10080,
                used_percent: 45.0,
                resets_at: Some(now + Duration::hours(18)),
            },
        ],
    };
    serde_json::to_string_pretty(&template).unwrap_or_else(|_| "{\n  \"models\": []\n}".to_string())
}

pub fn save_custom_models_raw(raw_json: &str) -> Result<CustomModelsFile, AppError> {
    let parsed: CustomModelsFile = serde_json::from_str(raw_json)
        .map_err(|e| AppError::InvalidInput(format!("Invalid models.json schema: {e}")))?;
    write_json_atomic(&custom_models_file_path(), &parsed)?;
    Ok(parsed)
}

/// Replace `codexbar-history` sourced entries with the freshly parsed set while preserving
/// any `live-transition` or `manual` entries.
pub fn sync_codexbar_history_entries(
    existing: &mut Vec<CycleHistoryEntry>,
    incoming: Vec<CycleHistoryEntry>,
) -> bool {
    let mut next: Vec<CycleHistoryEntry> = existing
        .iter()
        .filter(|e| e.source != "codexbar-history")
        .cloned()
        .collect();
    let mut seen: HashSet<String> = next.iter().map(|e| e.id.clone()).collect();

    for entry in incoming {
        if seen.insert(entry.id.clone()) {
            next.push(entry);
        }
    }

    next.sort_by(|a, b| b.resets_at.cmp(&a.resets_at));
    next.truncate(MAX_HISTORY_ENTRIES);

    let changed = next.len() != existing.len()
        || next
            .iter()
            .zip(existing.iter())
            .any(|(a, b)| a.id != b.id || (a.burned_percent - b.burned_percent).abs() > 0.05);

    if changed {
        *existing = next;
    }
    changed
}

/// Merge newly discovered completed cycles (from live rollovers)
/// into `~/.config/burnrate/history.json`, deduplicating by `id` and capping size.
pub fn merge_history_entries(
    existing: &mut Vec<CycleHistoryEntry>,
    incoming: Vec<CycleHistoryEntry>,
) -> bool {
    let mut seen: HashSet<String> = existing.iter().map(|e| e.id.clone()).collect();
    let mut changed = false;

    for entry in incoming {
        if seen.insert(entry.id.clone()) {
            existing.push(entry);
            changed = true;
        }
    }

    if changed {
        existing.sort_by(|a, b| b.resets_at.cmp(&a.resets_at));
        existing.truncate(MAX_HISTORY_ENTRIES);
    }

    changed
}

/// Detect reset cycle transitions between `last_seen` and current live windows.
/// Whenever a tracked window's `resets_at` advances past its prior `resets_at` (or prior passed),
/// record the finalized cycle's burned vs expired-unused percentages.
pub fn detect_live_rollovers(
    last_seen: &mut HashMap<String, LastSeenWindow>,
    current: &[QuotaWindow],
    now: DateTime<Utc>,
) -> Vec<CycleHistoryEntry> {
    let mut completed = Vec::new();

    for w in current {
        if w.source_kind == "mock" {
            continue;
        }
        let Some(curr_reset) = w.resets_at else {
            continue;
        };

        if let Some(prev) = last_seen.get(&w.id) {
            let advanced = curr_reset > prev.resets_at + Duration::minutes(15);
            let prev_elapsed = prev.resets_at <= now;
            if advanced && prev_elapsed {
                let burned = (prev.used_percent.clamp(0.0, 100.0) * 10.0).round() / 10.0;
                let expired = ((100.0 - burned) * 10.0).round() / 10.0;
                completed.push(CycleHistoryEntry {
                    id: format!("live:{}:{}", prev.id, prev.resets_at.timestamp() / 600),
                    provider: prev.provider.clone(),
                    provider_label: prev.provider_label.clone(),
                    window_label: prev.window_label.clone(),
                    window_kind: prev.window_kind,
                    resets_at: prev.resets_at,
                    burned_percent: burned,
                    expired_unused_percent: expired,
                    source: "live-transition".to_string(),
                    recorded_at: now,
                });
            }
        }

        last_seen.insert(
            w.id.clone(),
            LastSeenWindow {
                id: w.id.clone(),
                provider: w.provider.clone(),
                provider_label: w.provider_label.clone(),
                window_label: w.window_label.clone(),
                window_kind: w.window_kind,
                resets_at: curr_reset,
                used_percent: w.used_percent,
                seen_at: now,
            },
        );
    }

    completed
}
