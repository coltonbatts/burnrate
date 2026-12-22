use chrono::{DateTime, Duration as ChronoDuration, Local, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::io::{BufRead, Write};

use crate::codexbar;
use crate::models::{
    AppConfig, CreditBalance, CycleHistoryEntry, PaceStatus, QuotaSnapshot, QuotaWindow,
    RawQuotaWindow, SourceMode, SourceStatus, UrgencyTag, WindowKind, WindowPaceMetrics,
};
use crate::pacer;
use crate::scoring;
use crate::storage;

pub const AGENT_SCHEMA_VERSION: u32 = 1;
const STALE_THRESHOLD_SECS: i64 = 30 * 60;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DataFreshness {
    pub active_source: String,
    pub source_mode: SourceMode,
    pub codexbar_detected: bool,
    pub source_updated_at: Option<DateTime<Utc>>,
    pub data_age_seconds: Option<i64>,
    pub is_stale: bool,
    pub warning: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleInfo {
    pub active_schedule_label: String,
    pub active_hours_per_day: f64,
    pub active_start_hour: u8,
    pub active_end_hour: u8,
    pub include_weekends: bool,
    pub is_currently_active_hour: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentWindowStatus {
    pub id: String,
    pub window_kind: WindowKind,
    pub window_label: String,
    pub used_percent: f64,
    pub remaining_percent: f64,
    pub resets_at_utc: Option<DateTime<Utc>>,
    pub resets_at_local: Option<String>,
    pub seconds_until_reset: Option<i64>,
    pub countdown_label: String,
    pub wall_hours_left: f64,
    pub active_hours_left: f64,
    pub used_wall_clock_fallback: bool,
    pub target_pct_per_active_hour: f64,
    pub target_pct_per_day: f64,
    pub estimated_work_hours_left: f64,
    pub urgency_score: u32,
    pub urgency_tag: UrgencyTag,
    pub pace_status: PaceStatus,
    pub is_standby: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentSubscriptionStatus {
    pub priority_rank: usize,
    pub provider: String,
    pub provider_label: String,
    pub pace_status: PaceStatus,
    pub headline_advice: String,
    pub recommended_minutes_per_hour: f64,
    pub recommended_hours_for_session_budget: Option<f64>,
    pub load_fraction: f64,
    pub target_pct_per_active_hour: f64,
    pub target_pct_per_day: f64,
    pub start_session_now: bool,
    pub session_bottleneck: bool,
    pub sessions_needed_for_weekly: Option<f64>,
    pub usable_sessions_remaining: Option<f64>,
    pub five_hour_fill_pct_per_session: Option<f64>,
    pub monthly_plan_cost_usd: Option<f64>,
    pub at_risk_usd_this_cycle: Option<f64>,
    pub five_hour: Option<AgentWindowStatus>,
    pub weekly: Option<AgentWindowStatus>,
    pub extra_windows: Vec<AgentWindowStatus>,
    pub credits: Vec<CreditBalance>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FocusRecommendation {
    pub priority_rank: usize,
    pub provider: String,
    pub provider_label: String,
    pub pace_status: PaceStatus,
    pub recommended_minutes_per_hour: f64,
    pub allocated_hours: Option<f64>,
    pub action_now: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentSummary {
    pub hero_headline: String,
    pub hero_subtext: String,
    pub total_recommended_minutes_per_hour: f64,
    pub parallel_threads_needed: f64,
    pub available_hours_budget: Option<f64>,
    pub focus_order: Vec<FocusRecommendation>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderWasteStats {
    pub provider: String,
    pub provider_label: String,
    pub cycles_recorded: usize,
    pub avg_burned_percent: f64,
    pub avg_expired_unused_percent: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WasteHistorySummary {
    pub lookback_days: i64,
    pub total_cycles: usize,
    pub avg_burned_percent: f64,
    pub avg_expired_unused_percent: f64,
    pub by_provider: Vec<ProviderWasteStats>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentReport {
    pub schema_version: u32,
    pub generated_at_utc: DateTime<Utc>,
    pub generated_at_local: String,
    pub data_freshness: DataFreshness,
    pub schedule: ScheduleInfo,
    pub summary: AgentSummary,
    pub subscriptions: Vec<AgentSubscriptionStatus>,
    pub recent_waste_summary: WasteHistorySummary,
}

/// Build an `AgentReport` from an existing live `QuotaSnapshot`, `AppConfig`, and `CycleHistoryEntry` list.
/// Pure and deterministic (given `now`), used by both the Tauri HUD exporter and the headless CLI/MCP server.
pub fn build_agent_report(
    snapshot: &QuotaSnapshot,
    config: &AppConfig,
    history: &[CycleHistoryEntry],
    available_hours_today: Option<f64>,
) -> AgentReport {
    let now = snapshot.captured_at;
    let now_local = now.with_timezone(&Local);

    let source_updated_at = snapshot
        .source_status
        .codexbar_generated_at
        .or_else(|| snapshot.windows.iter().filter_map(|w| w.updated_at).max());

    let data_age_seconds = source_updated_at.map(|ts| (now - ts).num_seconds().max(0));
    let is_stale = snapshot.source_status.active_source != "mock"
        && data_age_seconds.is_some_and(|age| age > STALE_THRESHOLD_SECS);

    let mut warning = snapshot.source_status.warning.clone();
    if is_stale && warning.is_none() {
        if let Some(age) = data_age_seconds {
            warning = Some(format!(
                "Quota data is {}m old; verify CodexBar is running or refresh local snapshot.",
                age / 60
            ));
        }
    }

    let window_by_id: HashMap<&str, &QuotaWindow> = snapshot
        .windows
        .iter()
        .map(|w| (w.id.as_str(), w))
        .collect();

    let mut credits_by_provider: HashMap<String, Vec<CreditBalance>> = HashMap::new();
    for c in &snapshot.credits {
        credits_by_provider
            .entry(c.provider.clone())
            .or_default()
            .push(c.clone());
    }

    let mut windows_by_provider: HashMap<String, Vec<&QuotaWindow>> = HashMap::new();
    for w in &snapshot.windows {
        windows_by_provider
            .entry(w.provider.clone())
            .or_default()
            .push(w);
    }

    let budget_hours = available_hours_today.filter(|h| h.is_finite() && *h > 0.0);
    let total_load: f64 = snapshot
        .pacer
        .providers
        .iter()
        .map(|p| p.load_fraction.max(0.0))
        .sum();

    let mut subscriptions = Vec::with_capacity(snapshot.pacer.providers.len());
    let mut focus_order = Vec::new();
    let mut seen_providers: HashSet<String> = HashSet::new();

    for (idx, plan) in snapshot.pacer.providers.iter().enumerate() {
        seen_providers.insert(plan.provider.clone());
        let priority_rank = idx + 1;

        let five_hour = plan
            .five_hour
            .as_ref()
            .map(|m| to_agent_window_status(m, window_by_id.get(m.window_id.as_str()).copied()));
        let weekly = plan
            .weekly
            .as_ref()
            .map(|m| to_agent_window_status(m, window_by_id.get(m.window_id.as_str()).copied()));

        let mut covered_ids = HashSet::new();
        if let Some(ref fh) = five_hour {
            covered_ids.insert(fh.id.as_str());
        }
        if let Some(ref wk) = weekly {
            covered_ids.insert(wk.id.as_str());
        }

        let extra_windows: Vec<AgentWindowStatus> = windows_by_provider
            .get(&plan.provider)
            .map(|list| {
                list.iter()
                    .filter(|w| !covered_ids.contains(w.id.as_str()))
                    .map(|w| raw_window_to_agent_status(w))
                    .collect()
            })
            .unwrap_or_default();

        let allocated_hours = budget_hours.map(|budget| {
            if total_load <= 0.01 || plan.load_fraction <= 0.0 {
                0.0
            } else {
                let raw_share = budget * (plan.load_fraction / total_load);
                let max_needed = plan
                    .weekly
                    .as_ref()
                    .or(plan.five_hour.as_ref())
                    .map(|m| m.estimated_work_hours_left)
                    .unwrap_or(raw_share);
                round2(raw_share.min(max_needed.max(0.25)))
            }
        });

        let provider_credits = credits_by_provider
            .remove(&plan.provider)
            .unwrap_or_default();

        if plan.pace_status != PaceStatus::Done && plan.pace_status != PaceStatus::Standby {
            focus_order.push(FocusRecommendation {
                priority_rank,
                provider: plan.provider.clone(),
                provider_label: plan.provider_label.clone(),
                pace_status: plan.pace_status,
                recommended_minutes_per_hour: plan.recommended_minutes_per_hour,
                allocated_hours,
                action_now: plan.headline_advice.clone(),
            });
        }

        subscriptions.push(AgentSubscriptionStatus {
            priority_rank,
            provider: plan.provider.clone(),
            provider_label: plan.provider_label.clone(),
            pace_status: plan.pace_status,
            headline_advice: plan.headline_advice.clone(),
            recommended_minutes_per_hour: plan.recommended_minutes_per_hour,
            recommended_hours_for_session_budget: allocated_hours,
            load_fraction: plan.load_fraction,
            target_pct_per_active_hour: plan.target_pct_per_active_hour,
            target_pct_per_day: plan.target_pct_per_day,
            start_session_now: plan.start_session_now,
            session_bottleneck: plan.session_bottleneck,
            sessions_needed_for_weekly: plan.sessions_needed_for_weekly,
            usable_sessions_remaining: plan.usable_sessions_remaining,
            five_hour_fill_pct_per_session: plan.five_hour_fill_pct_per_session,
            monthly_plan_cost_usd: plan.monthly_plan_cost_usd,
            at_risk_usd_this_cycle: plan.at_risk_usd_this_cycle,
            five_hour,
            weekly,
            extra_windows,
            credits: provider_credits,
        });
    }

    // Include credit-only providers (e.g. OpenRouter balance without rolling windows) so agents see them too.
    let mut extra_credit_providers: Vec<(String, Vec<CreditBalance>)> =
        credits_by_provider.into_iter().collect();
    extra_credit_providers.sort_by(|a, b| a.0.cmp(&b.0));

    for (provider, credits) in extra_credit_providers {
        if seen_providers.contains(&provider) {
            continue;
        }
        let provider_label = credits
            .first()
            .map(|c| c.provider_label.clone())
            .unwrap_or_else(|| codexbar::format_provider_label(&provider));
        let balance_summary = credits
            .iter()
            .map(|c| c.balance_text.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        let priority_rank = subscriptions.len() + 1;
        subscriptions.push(AgentSubscriptionStatus {
            priority_rank,
            provider,
            provider_label,
            pace_status: PaceStatus::Standby,
            headline_advice: format!(
                "Credit balance ({balance_summary}) — pay-as-you-go, no expiring reset window."
            ),
            recommended_minutes_per_hour: 0.0,
            recommended_hours_for_session_budget: budget_hours.map(|_| 0.0),
            load_fraction: 0.0,
            target_pct_per_active_hour: 0.0,
            target_pct_per_day: 0.0,
            start_session_now: false,
            session_bottleneck: false,
            sessions_needed_for_weekly: None,
            usable_sessions_remaining: None,
            five_hour_fill_pct_per_session: None,
            monthly_plan_cost_usd: None,
            at_risk_usd_this_cycle: None,
            five_hour: None,
            weekly: None,
            extra_windows: Vec::new(),
            credits,
        });
    }

    let recent_waste_summary = build_waste_summary(history, now, 14);

    AgentReport {
        schema_version: AGENT_SCHEMA_VERSION,
        generated_at_utc: now,
        generated_at_local: now_local.to_rfc3339(),
        data_freshness: DataFreshness {
            active_source: snapshot.source_status.active_source.clone(),
            source_mode: snapshot.source_status.source_mode,
            codexbar_detected: snapshot.source_status.codexbar_detected,
            source_updated_at,
            data_age_seconds,
            is_stale,
            warning,
        },
        schedule: ScheduleInfo {
            active_schedule_label: snapshot.pacer.active_schedule_label.clone(),
            active_hours_per_day: snapshot.pacer.active_hours_per_day,
            active_start_hour: config.pacer_config.active_start_hour,
            active_end_hour: config.pacer_config.active_end_hour,
            include_weekends: config.pacer_config.include_weekends,
            is_currently_active_hour: snapshot.pacer.is_currently_active_hour,
        },
        summary: AgentSummary {
            hero_headline: snapshot.pacer.hero_headline.clone(),
            hero_subtext: snapshot.pacer.hero_subtext.clone(),
            total_recommended_minutes_per_hour: snapshot.pacer.total_minutes_per_hour,
            parallel_threads_needed: snapshot.pacer.parallel_threads_needed,
            available_hours_budget: budget_hours,
            focus_order,
        },
        subscriptions,
        recent_waste_summary,
    }
}

/// Compute a live snapshot and `AgentReport` directly from local disk (works even when the Tauri HUD is closed).
pub fn collect_headless_snapshot_and_report(
    available_hours_today: Option<f64>,
    persist_snapshot_files: bool,
) -> (QuotaSnapshot, AgentReport, Vec<CycleHistoryEntry>) {
    let _ = storage::ensure_config_dir();
    let config = storage::load_config();
    let nudges = storage::load_nudges();
    let mut history = storage::load_history();
    let now = Utc::now();

    let custom_path = storage::custom_models_file_path();
    let custom_exists = custom_path.is_file();
    let codexbar_result = codexbar::read_codexbar_snapshot();

    let (codexbar_detected, codexbar_path, codexbar_generated_at, codexbar_err) =
        match &codexbar_result {
            Ok(Some(res)) => (
                true,
                Some(res.snapshot_path.display().to_string()),
                res.generated_at,
                None,
            ),
            Ok(None) => (false, None, None, None),
            Err(err) => (false, None, None, Some(err.clone())),
        };

    let mut raw_windows: Vec<RawQuotaWindow> = Vec::new();
    let mut credits: Vec<CreditBalance> = Vec::new();
    let active_source: String;
    let mut warning = codexbar_err;

    match config.source_mode {
        SourceMode::Mock => {
            raw_windows = codexbar::generate_mock_windows(now);
            active_source = "mock".to_string();
        }
        SourceMode::Custom => match storage::load_custom_models() {
            Ok(Some(custom)) => {
                raw_windows = codexbar::parse_custom_models(&custom, now);
                active_source = "custom".to_string();
            }
            Ok(None) => {
                active_source = "custom".to_string();
                warning = Some("No models.json saved yet.".to_string());
            }
            Err(e) => {
                active_source = "custom".to_string();
                warning = Some(format!("Failed to read models.json: {e}"));
            }
        },
        SourceMode::Codexbar => {
            if let Ok(Some(res)) = codexbar_result {
                raw_windows = res.windows;
                credits = res.credits;
                active_source = "codexbar".to_string();
            } else {
                active_source = "codexbar".to_string();
                if warning.is_none() {
                    warning = Some(
                        "CodexBar local snapshot not found. Switch to Custom JSON or Mock mode."
                            .to_string(),
                    );
                }
            }
        }
        SourceMode::Auto => {
            if let Ok(Some(res)) = codexbar_result {
                raw_windows = res.windows;
                credits = res.credits;
                active_source = "codexbar".to_string();
            } else if let Ok(Some(custom)) = storage::load_custom_models() {
                raw_windows = codexbar::parse_custom_models(&custom, now);
                active_source = "custom".to_string();
            } else {
                raw_windows = codexbar::generate_mock_windows(now);
                active_source = "mock".to_string();
                if warning.is_none() {
                    warning = Some(
                        "CodexBar local snapshot not detected — showing mock data until synced."
                            .to_string(),
                    );
                }
            }
        }
    }

    let mut windows: Vec<QuotaWindow> = raw_windows
        .iter()
        .map(|raw| scoring::evaluate_window(raw, now, &nudges))
        .collect();
    scoring::sort_by_waste_risk(&mut windows);

    if active_source == "codexbar" {
        let cb_cycles = codexbar::read_codexbar_completed_cycles(now);
        let _ = storage::sync_codexbar_history_entries(&mut history, cb_cycles);
    }

    let calibrations = if active_source == "codexbar" {
        let series = codexbar::read_codexbar_history_series();
        pacer::calibrate_from_history(&series)
    } else {
        HashMap::new()
    };

    let pacer_summary =
        pacer::build_pacer_summary(&windows, &config.pacer_config, &calibrations, now);
    let most_urgent = windows.first().cloned();
    let tray_title = scoring::format_tray_title(most_urgent.as_ref());

    let snapshot = QuotaSnapshot {
        windows,
        credits,
        most_urgent,
        tray_title,
        source_status: SourceStatus {
            active_source,
            source_mode: config.source_mode,
            codexbar_detected,
            codexbar_path,
            codexbar_generated_at,
            custom_models_path: custom_path.display().to_string(),
            custom_models_exists: custom_exists,
            warning,
        },
        pacer: pacer_summary,
        captured_at: now,
    };

    let report = build_agent_report(&snapshot, &config, &history, available_hours_today);

    if persist_snapshot_files {
        let md = render_markdown_brief(&report);
        let _ = storage::save_agent_exports(&report, &md);
    }

    (snapshot, report, history)
}

/// Filter an `AgentReport` to a single provider (case-insensitive substring match on provider key or label).
pub fn filter_report_by_provider(mut report: AgentReport, provider_query: &str) -> AgentReport {
    let q = provider_query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return report;
    }
    report.subscriptions.retain(|s| {
        s.provider.to_ascii_lowercase().contains(&q)
            || s.provider_label.to_ascii_lowercase().contains(&q)
    });
    report.summary.focus_order.retain(|f| {
        f.provider.to_ascii_lowercase().contains(&q)
            || f.provider_label.to_ascii_lowercase().contains(&q)
    });
    report.recent_waste_summary.by_provider.retain(|p| {
        p.provider.to_ascii_lowercase().contains(&q)
            || p.provider_label.to_ascii_lowercase().contains(&q)
    });
    report
}

/// Render a clean, scannable Markdown brief suitable for CLI output, `status.md`, and agent tool responses.
pub fn render_markdown_brief(report: &AgentReport) -> String {
    let mut out = String::new();
    out.push_str("# Burnrate Live Status & Time Plan\n\n");
    out.push_str(&format!(
        "- **Captured:** `{}` (source: `{}`{})\n",
        report.generated_at_local,
        report.data_freshness.active_source,
        if report.data_freshness.is_stale {
            " · STALE"
        } else {
            ""
        }
    ));
    out.push_str(&format!(
        "- **Active Schedule:** {} ({:.0}h/day, currently {})\n",
        report.schedule.active_schedule_label,
        report.schedule.active_hours_per_day,
        if report.schedule.is_currently_active_hour {
            "in active hours"
        } else {
            "outside active hours"
        }
    ));
    out.push_str(&format!(
        "- **Headline:** **{}** — {}\n",
        report.summary.hero_headline, report.summary.hero_subtext
    ));
    if let Some(ref warn) = report.data_freshness.warning {
        out.push_str(&format!("- **Warning:** {warn}\n"));
    }
    out.push('\n');

    out.push_str("## Subscriptions (Priority Order)\n\n");
    if report.subscriptions.is_empty() {
        out.push_str("No matching subscriptions detected.\n\n");
    } else {
        for sub in &report.subscriptions {
            out.push_str(&format!(
                "### {}. {} (`{:?}`)\n",
                sub.priority_rank, sub.provider_label, sub.pace_status
            ));
            out.push_str(&format!("- **Action:** {}\n", sub.headline_advice));
            if sub.recommended_minutes_per_hour > 0.0 {
                let mut pace_line = format!(
                    "- **Time Pace:** ~{:.0} min/active-hr ({:.1}%/hr, {:.0}%/day)",
                    sub.recommended_minutes_per_hour,
                    sub.target_pct_per_active_hour,
                    sub.target_pct_per_day
                );
                if let Some(alloc) = sub.recommended_hours_for_session_budget {
                    pace_line.push_str(&format!(" · **Allocated today:** {:.2}h", alloc));
                }
                pace_line.push('\n');
                out.push_str(&pace_line);
            }
            if let Some(ref wk) = sub.weekly {
                out.push_str(&format!(
                    "- **Weekly:** {:.0}% left · resets in **{}** ({:.1}h active / {:.1}h wall) · resets at `{}`\n",
                    wk.remaining_percent,
                    wk.countdown_label,
                    wk.active_hours_left,
                    wk.wall_hours_left,
                    wk.resets_at_local.as_deref().unwrap_or("standby"),
                ));
            }
            if let Some(ref fh) = sub.five_hour {
                if fh.is_standby {
                    out.push_str(&format!(
                        "- **5-Hour Session:** {:.0}% ready (standby — timer starts on first prompt{})\n",
                        fh.remaining_percent,
                        if sub.start_session_now {
                            "; START NOW recommended"
                        } else {
                            ""
                        }
                    ));
                } else {
                    out.push_str(&format!(
                        "- **5-Hour Session:** {:.0}% left · resets in **{}** ({:.1}h wall) · resets at `{}`\n",
                        fh.remaining_percent,
                        fh.countdown_label,
                        fh.wall_hours_left,
                        fh.resets_at_local.as_deref().unwrap_or("unknown"),
                    ));
                }
            }
            if let (Some(needed), Some(usable), Some(fill)) = (
                sub.sessions_needed_for_weekly,
                sub.usable_sessions_remaining,
                sub.five_hour_fill_pct_per_session,
            ) {
                out.push_str(&format!(
                    "- **5H -> Weekly Coupling:** ~{needed:.1} full 5H sessions needed across ~{usable:.1} usable slots (~{fill:.0}% per slot{})\n",
                    if sub.session_bottleneck {
                        ", BOTTLENECK"
                    } else {
                        ""
                    }
                ));
            }
            if let Some(usd) = sub.at_risk_usd_this_cycle {
                out.push_str(&format!("- **Estimated Value Remaining:** ${usd:.2}\n"));
            }
            for c in &sub.credits {
                out.push_str(&format!("- **Credit Balance:** {}\n", c.balance_text));
            }
            out.push('\n');
        }
    }

    if report.recent_waste_summary.total_cycles > 0 {
        out.push_str(&format!(
            "## Recent {}d Cycle History ({} cycles)\n\n",
            report.recent_waste_summary.lookback_days, report.recent_waste_summary.total_cycles
        ));
        out.push_str(&format!(
            "- Overall: **{:.1}%** burned / **{:.1}%** expired unused\n",
            report.recent_waste_summary.avg_burned_percent,
            report.recent_waste_summary.avg_expired_unused_percent
        ));
        for stat in &report.recent_waste_summary.by_provider {
            out.push_str(&format!(
                "- **{}** ({} cycles): {:.1}% burned / {:.1}% expired unused\n",
                stat.provider_label,
                stat.cycles_recorded,
                stat.avg_burned_percent,
                stat.avg_expired_unused_percent
            ));
        }
    }

    out
}

fn to_agent_window_status(
    m: &WindowPaceMetrics,
    raw: Option<&QuotaWindow>,
) -> AgentWindowStatus {
    let resets_at_utc = raw.and_then(|w| w.resets_at);
    let resets_at_local = resets_at_utc.map(|ts| ts.with_timezone(&Local).to_rfc3339());
    let seconds_until_reset = raw.and_then(|w| w.seconds_until_reset);
    let countdown_label = if m.is_standby {
        "STANDBY".to_string()
    } else {
        scoring::format_compact_countdown(seconds_until_reset)
    };

    AgentWindowStatus {
        id: m.window_id.clone(),
        window_kind: m.window_kind,
        window_label: m.window_label.clone(),
        used_percent: raw
            .map(|w| w.used_percent)
            .unwrap_or_else(|| round1((100.0 - m.remaining_percent).clamp(0.0, 100.0))),
        remaining_percent: m.remaining_percent,
        resets_at_utc,
        resets_at_local,
        seconds_until_reset,
        countdown_label,
        wall_hours_left: m.wall_hours_left,
        active_hours_left: m.active_hours_left,
        used_wall_clock_fallback: m.used_wall_clock_fallback,
        target_pct_per_active_hour: m.target_pct_per_active_hour,
        target_pct_per_day: m.target_pct_per_day,
        estimated_work_hours_left: m.estimated_work_hours_left,
        urgency_score: raw.map(|w| w.urgency_score).unwrap_or(0),
        urgency_tag: raw.map(|w| w.urgency_tag).unwrap_or(UrgencyTag::Safe),
        pace_status: m.pace_status,
        is_standby: m.is_standby,
    }
}

fn raw_window_to_agent_status(w: &QuotaWindow) -> AgentWindowStatus {
    let wall_hours_left = w
        .seconds_until_reset
        .map(|s| round2((s.max(0) as f64) / 3600.0))
        .unwrap_or(0.0);
    AgentWindowStatus {
        id: w.id.clone(),
        window_kind: w.window_kind,
        window_label: w.window_label.clone(),
        used_percent: w.used_percent,
        remaining_percent: w.remaining_percent,
        resets_at_utc: w.resets_at,
        resets_at_local: w.resets_at.map(|ts| ts.with_timezone(&Local).to_rfc3339()),
        seconds_until_reset: w.seconds_until_reset,
        countdown_label: if w.is_standby {
            "STANDBY".to_string()
        } else {
            scoring::format_compact_countdown(w.seconds_until_reset)
        },
        wall_hours_left,
        active_hours_left: wall_hours_left,
        used_wall_clock_fallback: true,
        target_pct_per_active_hour: w.required_burn_pct_per_hour.unwrap_or(0.0),
        target_pct_per_day: 0.0,
        estimated_work_hours_left: 0.0,
        urgency_score: w.urgency_score,
        urgency_tag: w.urgency_tag,
        pace_status: if w.is_standby {
            PaceStatus::Standby
        } else {
            PaceStatus::OnPace
        },
        is_standby: w.is_standby,
    }
}

fn build_waste_summary(
    history: &[CycleHistoryEntry],
    now: DateTime<Utc>,
    lookback_days: i64,
) -> WasteHistorySummary {
    let cutoff = now - ChronoDuration::days(lookback_days);
    let recent: Vec<&CycleHistoryEntry> = history
        .iter()
        .filter(|e| e.resets_at >= cutoff)
        .collect();

    if recent.is_empty() {
        return WasteHistorySummary {
            lookback_days,
            total_cycles: 0,
            avg_burned_percent: 0.0,
            avg_expired_unused_percent: 0.0,
            by_provider: Vec::new(),
        };
    }

    let total_cycles = recent.len();
    let avg_burned_percent = round1(
        recent.iter().map(|e| e.burned_percent).sum::<f64>() / (total_cycles as f64),
    );
    let avg_expired_unused_percent = round1(
        recent
            .iter()
            .map(|e| e.expired_unused_percent)
            .sum::<f64>()
            / (total_cycles as f64),
    );

    let mut grouped: HashMap<String, Vec<&CycleHistoryEntry>> = HashMap::new();
    for e in recent {
        grouped.entry(e.provider.clone()).or_default().push(e);
    }

    let mut by_provider: Vec<ProviderWasteStats> = grouped
        .into_iter()
        .map(|(provider, items)| {
            let count = items.len();
            let label = items
                .first()
                .map(|e| e.provider_label.clone())
                .unwrap_or_else(|| codexbar::format_provider_label(&provider));
            let burned =
                round1(items.iter().map(|e| e.burned_percent).sum::<f64>() / (count as f64));
            let expired = round1(
                items
                    .iter()
                    .map(|e| e.expired_unused_percent)
                    .sum::<f64>()
                    / (count as f64),
            );
            ProviderWasteStats {
                provider,
                provider_label: label,
                cycles_recorded: count,
                avg_burned_percent: burned,
                avg_expired_unused_percent: expired,
            }
        })
        .collect();

    by_provider.sort_by(|a, b| {
        b.avg_expired_unused_percent
            .partial_cmp(&a.avg_expired_unused_percent)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.provider_label.cmp(&b.provider_label))
    });

    WasteHistorySummary {
        lookback_days,
        total_cycles,
        avg_burned_percent,
        avg_expired_unused_percent,
        by_provider,
    }
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

// ---------------------------------------------------------------------------
// Built-in MCP (Model Context Protocol) Stdio Server (JSON-RPC 2.0)
// ---------------------------------------------------------------------------

/// Run a standards-compliant MCP stdio server until EOF.
/// Any MCP-capable agent (Claude Desktop, Claude Code, Cursor, Codex, Antigravity, etc.)
/// can connect directly by invoking `burnrate mcp`.
pub fn run_mcp_stdio_server() -> std::io::Result<()> {
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let mut out = stdout.lock();

    for line_res in stdin.lock().lines() {
        let line = line_res?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(response) = handle_mcp_message(trimmed) {
            let serialized = serde_json::to_string(&response).unwrap_or_default();
            writeln!(out, "{serialized}")?;
            out.flush()?;
        }
    }
    Ok(())
}

/// Process a single JSON-RPC 2.0 MCP message and return an optional JSON-RPC response
/// (`None` for notifications that do not expect a reply).
pub fn handle_mcp_message(raw_line: &str) -> Option<Value> {
    let req: Value = match serde_json::from_str(raw_line) {
        Ok(v) => v,
        Err(err) => {
            return Some(json!({
                "jsonrpc": "2.0",
                "id": Value::Null,
                "error": {
                    "code": -32700,
                    "message": format!("Parse error: {err}")
                }
            }));
        }
    };

    let id = req.get("id").cloned();
    let method = req.get("method").and_then(Value::as_str).unwrap_or("");
    let params = req.get("params").cloned().unwrap_or_else(|| json!({}));

    // Notifications (no `id` field) do not receive a response.
    if id.is_none() || method.starts_with("notifications/") {
        return None;
    }
    let id = id.unwrap_or(Value::Null);

    let result = match method {
        "initialize" => {
            let client_version = params
                .get("protocolVersion")
                .and_then(Value::as_str)
                .unwrap_or("2024-11-05");
            Ok(json!({
                "protocolVersion": client_version,
                "capabilities": {
                    "tools": { "listChanged": false },
                    "resources": { "subscribe": false, "listChanged": false }
                },
                "serverInfo": {
                    "name": "burnrate",
                    "version": env!("CARGO_PKG_VERSION")
                },
                "instructions": "Burnrate monitors local AI subscription quotas (5-hour rolling sessions and 7-day weekly caps). Call get_quota_status to see exact time and % remaining on each subscription, get_time_plan to get a prioritized time-wise plan so no usage expires unused, or get_usage_history to inspect past cycle waste."
            }))
        }
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({
            "tools": [
                {
                    "name": "get_quota_status",
                    "description": "Get live remaining quota %, exact reset countdowns (active and wall-clock hours), urgency scores, and data freshness for every tracked AI subscription.",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "provider": {
                                "type": "string",
                                "description": "Optional provider filter (e.g. 'claude', 'codex', 'antigravity', 'gemini')."
                            }
                        }
                    }
                },
                {
                    "name": "get_time_plan",
                    "description": "Get a prioritized, time-wise action plan explaining what to use right now, how many minutes/hour or hours today to spend on each subscription, whether to start a 5-hour session now, and any crunch/bottleneck warnings before usage expires.",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "provider": {
                                "type": "string",
                                "description": "Optional provider filter."
                            },
                            "available_hours_today": {
                                "type": "number",
                                "description": "Optional number of hours the user has available to work today; allocates concrete hours per subscription."
                            }
                        }
                    }
                },
                {
                    "name": "get_usage_history",
                    "description": "Get completed quota reset cycles showing burned % vs expired-unused % to identify which subscriptions tend to lose unused capacity.",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "provider": {
                                "type": "string",
                                "description": "Optional provider filter."
                            },
                            "limit": {
                                "type": "integer",
                                "description": "Maximum number of recent cycles to return (default 25, max 200)."
                            }
                        }
                    }
                }
            ]
        })),
        "tools/call" => handle_mcp_tool_call(&params),
        "resources/list" => Ok(json!({
            "resources": [
                {
                    "uri": "burnrate://status.json",
                    "name": "Burnrate Live Status (JSON)",
                    "description": "Versioned JSON snapshot of all subscriptions, reset countdowns, and time-wise pacing recommendations.",
                    "mimeType": "application/json"
                },
                {
                    "uri": "burnrate://status.md",
                    "name": "Burnrate Live Brief (Markdown)",
                    "description": "Concise Markdown summary of time left on each subscription and recommended time allocation.",
                    "mimeType": "text/markdown"
                },
                {
                    "uri": "burnrate://config.json",
                    "name": "Burnrate Active Schedule & Config",
                    "description": "User's active working hours schedule, weekend setting, monthly plan costs, and nudge thresholds.",
                    "mimeType": "application/json"
                }
            ]
        })),
        "resources/read" => handle_mcp_resource_read(&params),
        other => Err((-32601, format!("Method not found: {other}"))),
    };

    match result {
        Ok(res) => Some(json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": res
        })),
        Err((code, message)) => Some(json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": {
                "code": code,
                "message": message
            }
        })),
    }
}

fn handle_mcp_tool_call(params: &Value) -> Result<Value, (i32, String)> {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or((-32602, "Missing tool name".to_string()))?;
    let args = params
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| json!({}));

    let provider = args
        .get("provider")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());

    match name {
        "get_quota_status" => {
            let (_, mut report, _) = collect_headless_snapshot_and_report(None, true);
            if let Some(p) = provider {
                report = filter_report_by_provider(report, p);
            }
            let json_text = serde_json::to_string_pretty(&report).unwrap_or_default();
            Ok(json!({
                "content": [
                    { "type": "text", "text": json_text }
                ],
                "structuredContent": report
            }))
        }
        "get_time_plan" => {
            let available_hours = args.get("available_hours_today").and_then(Value::as_f64);
            let (_, mut report, _) = collect_headless_snapshot_and_report(available_hours, true);
            if let Some(p) = provider {
                report = filter_report_by_provider(report, p);
            }
            let brief = render_markdown_brief(&report);
            Ok(json!({
                "content": [
                    { "type": "text", "text": brief }
                ],
                "structuredContent": report
            }))
        }
        "get_usage_history" => {
            let limit = args
                .get("limit")
                .and_then(Value::as_u64)
                .unwrap_or(25)
                .clamp(1, 200) as usize;
            let (_, report, mut history) = collect_headless_snapshot_and_report(None, false);
            if let Some(p) = provider {
                let q = p.to_ascii_lowercase();
                history.retain(|h| {
                    h.provider.to_ascii_lowercase().contains(&q)
                        || h.provider_label.to_ascii_lowercase().contains(&q)
                });
            }
            history.truncate(limit);
            let payload = json!({
                "summary": report.recent_waste_summary,
                "cycles": history
            });
            let json_text = serde_json::to_string_pretty(&payload).unwrap_or_default();
            Ok(json!({
                "content": [
                    { "type": "text", "text": json_text }
                ],
                "structuredContent": payload
            }))
        }
        other => Err((-32602, format!("Unknown tool: {other}"))),
    }
}

fn handle_mcp_resource_read(params: &Value) -> Result<Value, (i32, String)> {
    let uri = params
        .get("uri")
        .and_then(Value::as_str)
        .ok_or((-32602, "Missing resource uri".to_string()))?;

    match uri {
        "burnrate://status.json" => {
            let (_, report, _) = collect_headless_snapshot_and_report(None, true);
            let text = serde_json::to_string_pretty(&report).unwrap_or_default();
            Ok(json!({
                "contents": [{
                    "uri": uri,
                    "mimeType": "application/json",
                    "text": text
                }]
            }))
        }
        "burnrate://status.md" => {
            let (_, report, _) = collect_headless_snapshot_and_report(None, true);
            let text = render_markdown_brief(&report);
            Ok(json!({
                "contents": [{
                    "uri": uri,
                    "mimeType": "text/markdown",
                    "text": text
                }]
            }))
        }
        "burnrate://config.json" => {
            let config = storage::load_config();
            let text = serde_json::to_string_pretty(&config).unwrap_or_default();
            Ok(json!({
                "contents": [{
                    "uri": uri,
                    "mimeType": "application/json",
                    "text": text
                }]
            }))
        }
        other => Err((-32602, format!("Unknown resource URI: {other}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{AppConfig, NudgeState};

    #[test]
    fn agent_report_builds_priority_plan_and_allocates_budget_hours() {
        let now = Utc::now();
        let raw = codexbar::generate_mock_windows(now);
        let mut windows: Vec<QuotaWindow> = raw
            .iter()
            .map(|r| scoring::evaluate_window(r, now, &NudgeState::default()))
            .collect();
        scoring::sort_by_waste_risk(&mut windows);

        let config = AppConfig::default();
        let pacer_summary =
            pacer::build_pacer_summary(&windows, &config.pacer_config, &HashMap::new(), now);
        let snap = QuotaSnapshot {
            most_urgent: windows.first().cloned(),
            tray_title: scoring::format_tray_title(windows.first()),
            windows,
            credits: vec![CreditBalance {
                provider: "openrouter".to_string(),
                provider_label: "OpenRouter".to_string(),
                balance_text: "$25.00".to_string(),
                updated_at: Some(now),
            }],
            source_status: SourceStatus {
                active_source: "mock".to_string(),
                source_mode: SourceMode::Mock,
                codexbar_detected: false,
                codexbar_path: None,
                codexbar_generated_at: Some(now),
                custom_models_path: "~/.config/burnrate/models.json".to_string(),
                custom_models_exists: false,
                warning: None,
            },
            pacer: pacer_summary,
            captured_at: now,
        };

        let report = build_agent_report(&snap, &config, &[], Some(4.0));
        assert_eq!(report.schema_version, AGENT_SCHEMA_VERSION);
        assert!(!report.subscriptions.is_empty());
        assert!(report
            .subscriptions
            .iter()
            .any(|s| s.provider == "openrouter" && !s.credits.is_empty()));
        assert_eq!(report.summary.available_hours_budget, Some(4.0));
        let md = render_markdown_brief(&report);
        assert!(md.contains("Burnrate Live Status & Time Plan"));
    }

    #[test]
    fn mcp_initialize_and_tools_list_return_valid_jsonrpc() {
        let init = handle_mcp_message(
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05"}}"#,
        )
        .expect("initialize should respond");
        assert_eq!(init["jsonrpc"], "2.0");
        assert_eq!(init["id"], 1);
        assert_eq!(init["result"]["serverInfo"]["name"], "burnrate");

        let notif = handle_mcp_message(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#);
        assert!(notif.is_none());

        let tools = handle_mcp_message(r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#)
            .expect("tools/list should respond");
        let list = tools["result"]["tools"].as_array().expect("tools array");
        assert_eq!(list.len(), 3);
    }
}
