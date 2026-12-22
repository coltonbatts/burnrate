use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON parse error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Invalid input: {0}")]
    InvalidInput(String),
    #[error("Window error: {0}")]
    Window(String),
}

impl Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::ser::Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowKind {
    FiveHour,
    Weekly,
}

impl WindowKind {
    pub fn from_minutes(minutes: u32) -> Self {
        if minutes <= 360 {
            Self::FiveHour
        } else {
            Self::Weekly
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::FiveHour => "5H",
            Self::Weekly => "7D",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum UrgencyTag {
    Safe,
    UseIt,
    Expiring,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawQuotaWindow {
    pub id: String,
    pub provider: String,
    pub provider_label: String,
    pub window_label: String,
    pub window_kind: WindowKind,
    pub window_minutes: u32,
    pub used_percent: f64,
    pub resets_at: Option<DateTime<Utc>>,
    pub reset_description: Option<String>,
    pub updated_at: Option<DateTime<Utc>>,
    pub source_kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuotaWindow {
    pub id: String,
    pub provider: String,
    pub provider_label: String,
    pub window_label: String,
    pub window_kind: WindowKind,
    pub window_minutes: u32,
    pub used_percent: f64,
    pub remaining_percent: f64,
    pub resets_at: Option<DateTime<Utc>>,
    pub reset_description: Option<String>,
    pub updated_at: Option<DateTime<Utc>>,
    pub source_kind: String,
    pub seconds_until_reset: Option<i64>,
    pub required_burn_pct_per_hour: Option<f64>,
    pub urgency_score: u32,
    pub urgency_tag: UrgencyTag,
    pub is_standby: bool,
    pub snoozed_until: Option<DateTime<Utc>>,
    pub dismissed_for_cycle: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreditBalance {
    pub provider: String,
    pub provider_label: String,
    pub balance_text: String,
    pub updated_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceMode {
    Auto,
    Codexbar,
    Custom,
    Mock,
}

impl Default for SourceMode {
    fn default() -> Self {
        Self::Auto
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceStatus {
    pub active_source: String,
    pub source_mode: SourceMode,
    pub codexbar_detected: bool,
    pub codexbar_path: Option<String>,
    pub codexbar_generated_at: Option<DateTime<Utc>>,
    pub custom_models_path: String,
    pub custom_models_exists: bool,
    pub warning: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuotaSnapshot {
    pub windows: Vec<QuotaWindow>,
    pub credits: Vec<CreditBalance>,
    pub most_urgent: Option<QuotaWindow>,
    pub tray_title: String,
    pub source_status: SourceStatus,
    pub pacer: PacerSummary,
    pub captured_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaceStatus {
    Standby,
    Done,
    Coasting,
    OnPace,
    Push,
    OverCapacity,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PacerConfig {
    /// Local start hour of daily active window (0..=23). Default: 9 (9 AM).
    pub active_start_hour: u8,
    /// Local end hour of daily active window (1..=24). Default: 18 (6 PM).
    pub active_end_hour: u8,
    /// Whether Saturday and Sunday count as active days. Default: true.
    pub include_weekends: bool,
    /// Optional monthly subscription cost in USD per provider key (e.g. "claude" -> 200.0).
    #[serde(default)]
    pub monthly_plan_cost_usd: HashMap<String, f64>,
}

impl Default for PacerConfig {
    fn default() -> Self {
        Self {
            active_start_hour: 9,
            active_end_hour: 18,
            include_weekends: true,
            monthly_plan_cost_usd: HashMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowPaceMetrics {
    pub window_id: String,
    pub window_kind: WindowKind,
    pub window_label: String,
    pub remaining_percent: f64,
    pub active_hours_left: f64,
    pub wall_hours_left: f64,
    pub used_wall_clock_fallback: bool,
    pub target_pct_per_active_hour: f64,
    pub target_pct_per_day: f64,
    pub observed_pct_per_active_hour: Option<f64>,
    pub effective_pct_per_active_hour: f64,
    pub is_calibrated: bool,
    pub calibration_samples: u32,
    pub estimated_work_hours_left: f64,
    pub pace_multiplier: f64,
    pub pace_status: PaceStatus,
    pub is_standby: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderPacePlan {
    pub provider: String,
    pub provider_label: String,
    pub is_big_three: bool,
    pub big_three_group: Option<String>,
    pub driving_window_id: Option<String>,
    pub driving_window_kind: Option<WindowKind>,
    pub five_hour: Option<WindowPaceMetrics>,
    pub weekly: Option<WindowPaceMetrics>,
    pub target_pct_per_active_hour: f64,
    pub target_pct_per_day: f64,
    pub headline_advice: String,
    pub recommended_minutes_per_hour: f64,
    pub load_fraction: f64,
    pub pace_status: PaceStatus,
    pub five_hour_to_weekly_ratio: Option<f64>,
    pub ratio_is_calibrated: bool,
    pub sessions_needed_for_weekly: Option<f64>,
    pub usable_sessions_remaining: Option<f64>,
    /// Percentage of each remaining 5-hour session bar you need to fill to hit 0% by weekly reset.
    pub five_hour_fill_pct_per_session: Option<f64>,
    pub session_bottleneck: bool,
    pub start_session_now: bool,
    pub monthly_plan_cost_usd: Option<f64>,
    pub at_risk_usd_this_cycle: Option<f64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PacerSummary {
    pub active_hours_per_day: f64,
    pub active_schedule_label: String,
    pub is_currently_active_hour: bool,
    pub hero_headline: String,
    pub hero_subtext: String,
    pub total_load_fraction: f64,
    pub total_minutes_per_hour: f64,
    pub parallel_threads_needed: f64,
    pub calibrated_provider_count: u32,
    pub providers: Vec<ProviderPacePlan>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CycleHistoryEntry {
    pub id: String,
    pub provider: String,
    pub provider_label: String,
    pub window_label: String,
    pub window_kind: WindowKind,
    pub resets_at: DateTime<Utc>,
    pub burned_percent: f64,
    pub expired_unused_percent: f64,
    pub source: String,
    pub recorded_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NudgeConfig {
    pub notifications_enabled: bool,
    pub five_hour_notify_minutes: u32,
    pub five_hour_min_remaining_pct: f64,
    pub weekly_notify_hours: Vec<u32>,
    pub weekly_min_remaining_pct: f64,
}

impl Default for NudgeConfig {
    fn default() -> Self {
        Self {
            notifications_enabled: true,
            five_hour_notify_minutes: 60,
            five_hour_min_remaining_pct: 40.0,
            weekly_notify_hours: vec![24, 4],
            weekly_min_remaining_pct: 25.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    Light,
    Dark,
}

impl Default for ThemeMode {
    fn default() -> Self {
        Self::Light
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HudMode {
    Expanded,
    Slim,
}

impl Default for HudMode {
    fn default() -> Self {
        Self::Expanded
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    pub theme: ThemeMode,
    pub always_on_top: bool,
    pub hud_mode: HudMode,
    pub source_mode: SourceMode,
    pub nudge_config: NudgeConfig,
    #[serde(default)]
    pub pacer_config: PacerConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            theme: ThemeMode::Light,
            always_on_top: true,
            hud_mode: HudMode::Expanded,
            source_mode: SourceMode::Auto,
            nudge_config: NudgeConfig::default(),
            pacer_config: PacerConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NudgeState {
    pub snoozed_until: HashMap<String, DateTime<Utc>>,
    pub dismissed_cycles: HashMap<String, String>,
    pub notified_keys: HashMap<String, DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LastSeenWindow {
    pub id: String,
    pub provider: String,
    pub provider_label: String,
    pub window_label: String,
    pub window_kind: WindowKind,
    pub resets_at: DateTime<Utc>,
    pub used_percent: f64,
    pub seen_at: DateTime<Utc>,
}

/// Custom local schema for `~/.config/burnrate/models.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomModelsFile {
    pub models: Vec<CustomModelEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomModelEntry {
    pub id: Option<String>,
    pub provider: String,
    pub window_label: String,
    pub window_minutes: u32,
    pub used_percent: f64,
    pub resets_at: Option<DateTime<Utc>>,
}
