use chrono::{DateTime, Datelike, Local, TimeZone, Timelike, Utc, Weekday};
use std::collections::HashMap;

use crate::codexbar::ProviderHistorySeries;
use crate::models::{
    PaceStatus, PacerConfig, PacerSummary, ProviderPacePlan, QuotaWindow, WindowKind,
    WindowPaceMetrics,
};

/// Default baseline velocity (%/active-hour) when no personal history exists yet:
/// - 5H window: 20%/hr (clears 100% evenly across a 5-hour session)
/// - 7D window: 2.5%/hr (clears 100% evenly across ~40 active work hours/week)
const DEFAULT_FIVE_HOUR_VELOCITY: f64 = 20.0;
const DEFAULT_WEEKLY_VELOCITY: f64 = 2.5;

/// Default prior for how much of a 7D weekly cap one full 100% 5H session burns (%).
const DEFAULT_FIVE_HOUR_TO_WEEKLY_RATIO: f64 = 15.0;

#[derive(Debug, Clone, Default)]
pub struct ProviderCalibration {
    /// Observed personal active burn velocity (%/active-hr) for 5H windows.
    pub five_hour_velocity: Option<f64>,
    pub five_hour_samples: u32,
    /// Observed personal active burn velocity (%/active-hr) for 7D windows.
    pub weekly_velocity: Option<f64>,
    pub weekly_samples: u32,
    /// Empirical ratio k: % of weekly cap burned by one full 100% 5H session.
    pub five_hour_to_weekly_ratio: Option<f64>,
}

/// Compute exact active hours overlapping `[start, end]` under the user's daily schedule.
/// Generic over `TimeZone` so production uses `Local` and unit tests use deterministic offsets.
pub fn compute_active_hours_between<Tz: TimeZone>(
    start: DateTime<Tz>,
    end: DateTime<Tz>,
    cfg: &PacerConfig,
) -> f64 {
    if end <= start {
        return 0.0;
    }

    let start_h = cfg.active_start_hour.min(23) as i64;
    let end_h = (cfg.active_end_hour as i64).clamp(start_h + 1, 24);
    let win_start_sec = start_h * 3600;
    let win_end_sec = end_h * 3600;

    let start_date = start.date_naive();
    let end_date = end.date_naive();

    let mut total_secs: i64 = 0;
    let mut day = start_date;

    while day <= end_date {
        let is_weekend = matches!(day.weekday(), Weekday::Sat | Weekday::Sun);
        if cfg.include_weekends || !is_weekend {
            let day_lo = if day == start_date {
                (start.num_seconds_from_midnight() as i64).max(win_start_sec)
            } else {
                win_start_sec
            };
            let day_hi = if day == end_date {
                (end.num_seconds_from_midnight() as i64).min(win_end_sec)
            } else {
                win_end_sec
            };

            if day_hi > day_lo {
                total_secs += day_hi - day_lo;
            }
        }

        match day.succ_opt() {
            Some(next) => day = next,
            None => break,
        }
    }

    (total_secs as f64) / 3600.0
}

pub fn is_active_at<Tz: TimeZone>(dt: DateTime<Tz>, cfg: &PacerConfig) -> bool {
    let is_weekend = matches!(dt.weekday(), Weekday::Sat | Weekday::Sun);
    if !cfg.include_weekends && is_weekend {
        return false;
    }
    let start_h = cfg.active_start_hour.min(23) as u32;
    let end_h = (cfg.active_end_hour as u32).clamp(start_h + 1, 24);
    let hour = dt.hour();
    hour >= start_h && hour < end_h
}

/// Empirically calibrate personal active burn velocity and 5H-to-7D coupling ratio
/// per provider from CodexBar's local minute-by-minute history series.
pub fn calibrate_from_history(series_list: &[ProviderHistorySeries]) -> HashMap<String, ProviderCalibration> {
    let mut by_provider: HashMap<String, Vec<&ProviderHistorySeries>> = HashMap::new();
    for s in series_list {
        by_provider.entry(s.provider.clone()).or_default().push(s);
    }

    let mut result: HashMap<String, ProviderCalibration> = HashMap::new();

    for (provider, list) in by_provider {
        let mut cal = ProviderCalibration::default();

        let mut five_hour_rates: Vec<f64> = Vec::new();
        let mut weekly_rates: Vec<f64> = Vec::new();

        for series in &list {
            let rates = extract_active_burst_rates(&series.points, series.window_kind);
            match series.window_kind {
                WindowKind::FiveHour => five_hour_rates.extend(rates),
                WindowKind::Weekly => weekly_rates.extend(rates),
            }
        }

        if !five_hour_rates.is_empty() {
            cal.five_hour_samples = five_hour_rates.len() as u32;
            cal.five_hour_velocity = median(&mut five_hour_rates).map(round1);
        }
        if !weekly_rates.is_empty() {
            cal.weekly_samples = weekly_rates.len() as u32;
            cal.weekly_velocity = median(&mut weekly_rates).map(round2);
        }

        // Estimate 5H -> 7D coupling ratio k (% of weekly burned per 100% of 5H).
        let fh_series = list.iter().find(|s| s.window_kind == WindowKind::FiveHour);
        let wk_series = list.iter().find(|s| s.window_kind == WindowKind::Weekly);
        if let (Some(fh), Some(wk)) = (fh_series, wk_series) {
            cal.five_hour_to_weekly_ratio = estimate_coupling_ratio(&fh.points, &wk.points);
        }

        result.insert(provider, cal);
    }

    result
}

/// Extract active burn rates (%/active-hour) by grouping contiguous active usage bursts
/// so idle hours and 1-minute quantization noise do not distort the velocity estimate.
fn extract_active_burst_rates(
    points: &[crate::codexbar::HistorySamplePoint],
    kind: WindowKind,
) -> Vec<f64> {
    if points.len() < 2 {
        return Vec::new();
    }

    let (min_rate, max_rate, min_burst_delta) = match kind {
        WindowKind::FiveHour => (2.0, 100.0, 2.0),
        WindowKind::Weekly => (0.25, 25.0, 1.0),
    };

    let mut rates = Vec::new();
    let mut burst_delta = 0.0_f64;
    let mut burst_secs = 0_i64;

    let flush_burst = |delta: f64, secs: i64, out: &mut Vec<f64>| {
        if delta >= min_burst_delta && secs > 0 {
            // Clamp minimum burst window to 15m so brief bursts don't explode to 200%/hr.
            let hours = (secs.max(15 * 60) as f64) / 3600.0;
            let rate = delta / hours;
            if rate >= min_rate && rate <= max_rate {
                out.push(rate);
            }
        }
    };

    for pair in points.windows(2) {
        let p0 = &pair[0];
        let p1 = &pair[1];
        let dt_secs = (p1.captured_at - p0.captured_at).num_seconds();
        let d_used = p1.used_percent - p0.used_percent;

        // Same cycle check: either reset timestamps agree within 30m or usage is non-decreasing.
        let same_cycle = match (p0.resets_at, p1.resets_at) {
            (Some(r0), Some(r1)) => (r1 - r0).num_seconds().abs() <= 1800,
            _ => d_used >= 0.0,
        };

        if same_cycle && (30..=3600).contains(&dt_secs) && d_used > 0.15 {
            burst_delta += d_used;
            burst_secs += dt_secs;
        } else if same_cycle && (1..=1200).contains(&dt_secs) && d_used >= -0.05 && burst_delta > 0.0 {
            // Short pause (<= 20m) inside an active session counts toward session duration.
            burst_secs += dt_secs;
        } else {
            flush_burst(burst_delta, burst_secs, &mut rates);
            burst_delta = 0.0;
            burst_secs = 0;
        }
    }

    flush_burst(burst_delta, burst_secs, &mut rates);
    rates
}

/// Estimate how much of the 7D weekly cap (%) is burned by one full 100% 5H session.
fn estimate_coupling_ratio(
    fh_points: &[crate::codexbar::HistorySamplePoint],
    wk_points: &[crate::codexbar::HistorySamplePoint],
) -> Option<f64> {
    if fh_points.len() < 2 || wk_points.len() < 2 {
        return None;
    }

    let mut samples: Vec<f64> = Vec::new();
    let mut i = 0;

    while i + 1 < fh_points.len() {
        let start_pt = &fh_points[i];
        let mut end_idx = i;

        // Walk forward within the same 5H cycle to accumulate a clean >=10% 5H burn span.
        while end_idx + 1 < fh_points.len() {
            let next_pt = &fh_points[end_idx + 1];
            let dt = (next_pt.captured_at - fh_points[end_idx].captured_at).num_seconds();
            let same_cycle = match (start_pt.resets_at, next_pt.resets_at) {
                (Some(r0), Some(r1)) => (r1 - r0).num_seconds().abs() <= 1800,
                _ => next_pt.used_percent >= fh_points[end_idx].used_percent,
            };
            if !same_cycle || dt > 5400 {
                break;
            }
            end_idx += 1;
            if fh_points[end_idx].used_percent - start_pt.used_percent >= 12.0 {
                break;
            }
        }

        let end_pt = &fh_points[end_idx];
        let d_5h = end_pt.used_percent - start_pt.used_percent;
        if d_5h >= 10.0 {
            if let (Some(w0), Some(w1)) = (
                nearest_point(wk_points, start_pt.captured_at, 900),
                nearest_point(wk_points, end_pt.captured_at, 900),
            ) {
                let d_7d = w1.used_percent - w0.used_percent;
                if d_7d > 0.5 {
                    let k = (d_7d / d_5h) * 100.0;
                    if (4.0..=60.0).contains(&k) {
                        samples.push(k);
                    }
                }
            }
        }

        i = end_idx + 1;
    }

    median(&mut samples).map(round1)
}

fn nearest_point<'a>(
    points: &'a [crate::codexbar::HistorySamplePoint],
    target: DateTime<Utc>,
    max_delta_secs: i64,
) -> Option<&'a crate::codexbar::HistorySamplePoint> {
    let idx = points.partition_point(|p| p.captured_at < target);
    let mut best: Option<(i64, &crate::codexbar::HistorySamplePoint)> = None;

    for cand_idx in [idx.saturating_sub(1), idx] {
        if let Some(pt) = points.get(cand_idx) {
            let diff = (pt.captured_at - target).num_seconds().abs();
            if diff <= max_delta_secs {
                match best {
                    Some((prev_diff, _)) if diff >= prev_diff => {}
                    _ => best = Some((diff, pt)),
                }
            }
        }
    }

    best.map(|(_, pt)| pt)
}

/// Evaluate the full PacerSummary across all active windows for the current local time.
pub fn build_pacer_summary(
    windows: &[QuotaWindow],
    cfg: &PacerConfig,
    calibrations: &HashMap<String, ProviderCalibration>,
    now_utc: DateTime<Utc>,
) -> PacerSummary {
    let now_local = now_utc.with_timezone(&Local);
    build_pacer_summary_in_tz(windows, cfg, calibrations, now_local)
}

pub fn build_pacer_summary_in_tz<Tz: TimeZone>(
    windows: &[QuotaWindow],
    cfg: &PacerConfig,
    calibrations: &HashMap<String, ProviderCalibration>,
    now_local: DateTime<Tz>,
) -> PacerSummary
where
    Tz::Offset: Copy,
{
    let tz = now_local.timezone();
    let start_h = cfg.active_start_hour.min(23);
    let end_h = cfg.active_end_hour.clamp(start_h + 1, 24);
    let active_hours_per_day = (end_h - start_h) as f64;
    let days_label = if cfg.include_weekends { "Daily" } else { "Mon–Fri" };
    let active_schedule_label = format!("{start_h:02}:00–{end_h:02}:00 · {days_label}");
    let is_currently_active_hour = is_active_at(now_local.clone(), cfg);

    // Group windows by provider key.
    let mut by_provider: HashMap<String, Vec<&QuotaWindow>> = HashMap::new();
    for w in windows {
        by_provider.entry(w.provider.clone()).or_default().push(w);
    }

    let mut providers: Vec<ProviderPacePlan> = Vec::new();
    let mut calibrated_provider_count: u32 = 0;

    for (provider, list) in by_provider {
        let provider_label = list
            .first()
            .map(|w| w.provider_label.clone())
            .unwrap_or_else(|| provider.clone());
        let big_three_group = big_three_label(&provider);
        let is_big_three = big_three_group.is_some();

        let cal = calibrations.get(&provider);

        let five_hour_win = list.iter().copied().find(|w| w.window_kind == WindowKind::FiveHour);
        let weekly_win = list.iter().copied().find(|w| w.window_kind == WindowKind::Weekly);

        let five_hour_metrics = five_hour_win.map(|w| {
            evaluate_window_pace(
                w,
                cfg,
                &now_local,
                &tz,
                cal.and_then(|c| c.five_hour_velocity),
                cal.map(|c| c.five_hour_samples).unwrap_or(0),
            )
        });
        let weekly_metrics = weekly_win.map(|w| {
            evaluate_window_pace(
                w,
                cfg,
                &now_local,
                &tz,
                cal.and_then(|c| c.weekly_velocity),
                cal.map(|c| c.weekly_samples).unwrap_or(0),
            )
        });

        let any_calibrated = five_hour_metrics.as_ref().is_some_and(|m| m.is_calibrated)
            || weekly_metrics.as_ref().is_some_and(|m| m.is_calibrated);
        if any_calibrated {
            calibrated_provider_count += 1;
        }

        // Weekly-first driving rule:
        // The Weekly cap is the real finish line (unused weekly quota expires forever).
        // The 5-hour window is only a throughput gate unless no weekly cap exists.
        let driving: Option<&WindowPaceMetrics> = match (&weekly_metrics, &five_hour_metrics) {
            (Some(wk), _) if !wk.is_standby => Some(wk),
            (_, Some(fh)) if !fh.is_standby => Some(fh),
            (Some(wk), _) => Some(wk),
            (None, Some(fh)) => Some(fh),
            (None, None) => None,
        };

        // 5H <-> Weekly session coupling analysis.
        let empirical_k = cal.and_then(|c| c.five_hour_to_weekly_ratio);
        let (ratio_k, ratio_is_calibrated) = match (five_hour_metrics.as_ref(), weekly_metrics.as_ref()) {
            (Some(_), Some(_)) => match empirical_k {
                Some(k) => (Some(k), true),
                None => (Some(DEFAULT_FIVE_HOUR_TO_WEEKLY_RATIO), false),
            },
            _ => (None, false),
        };

        let (
            sessions_needed,
            usable_sessions,
            five_hour_fill_pct_per_session,
            session_bottleneck,
            start_session_now,
        ) = match (five_hour_metrics.as_ref(), weekly_metrics.as_ref(), ratio_k) {
            (Some(fh), Some(wk), Some(k)) if !wk.is_standby && wk.remaining_percent > 1.0 => {
                let needed = round1(wk.remaining_percent / k.max(1.0));
                // Each 5-hour slot fits roughly once every ~4.5 active hours (allowing edge overlap).
                let usable = round1((wk.active_hours_left / 4.5).max(0.5));
                // How much of each remaining 5-hour session bar (%) you need to fill to hit 0% weekly.
                let weekly_per_slot = wk.remaining_percent / usable.max(1.0);
                let fill_pct = round1((weekly_per_slot / k.max(1.0)) * 100.0);
                let bottleneck = needed > usable + 0.15 || fill_pct >= 95.0;
                let start_now = fh.is_standby
                    && wk.remaining_percent >= 20.0
                    && (bottleneck || fill_pct >= 65.0 || wk.pace_multiplier >= 0.85);
                (Some(needed), Some(usable), Some(fill_pct), bottleneck, start_now)
            }
            _ => (None, None, None, false, false),
        };

        let load_fraction = driving
            .map(|d| {
                if d.is_standby || d.remaining_percent <= 0.5 {
                    0.0
                } else {
                    d.pace_multiplier.clamp(0.0, 4.0)
                }
            })
            .unwrap_or(0.0);

        let target_pct_per_active_hour = driving
            .map(|d| d.target_pct_per_active_hour)
            .unwrap_or(0.0);

        let target_pct_per_day = driving
            .map(|d| d.target_pct_per_day)
            .unwrap_or(0.0);

        // Weekly-first status: a crunch on 5H session slots elevates status to OverCapacity/Push,
        // while a calm weekly cap stays OnPace/Coasting even if the current 5H timer is nearly up.
        let pace_status = if let Some(wk) = weekly_metrics.as_ref().filter(|w| !w.is_standby) {
            if wk.remaining_percent <= 0.5 {
                PaceStatus::Done
            } else if session_bottleneck || five_hour_fill_pct_per_session.is_some_and(|f| f >= 85.0) {
                PaceStatus::OverCapacity
            } else if five_hour_fill_pct_per_session.is_some_and(|f| f >= 55.0)
                || wk.pace_multiplier > 1.20
            {
                PaceStatus::Push
            } else if wk.pace_multiplier > 0.70 {
                PaceStatus::OnPace
            } else {
                PaceStatus::Coasting
            }
        } else {
            // Providers with only a rolling 5H window (no weekly cap) stay calm/informational.
            match five_hour_metrics.as_ref() {
                Some(fh) if fh.is_standby => PaceStatus::Standby,
                Some(fh) if fh.remaining_percent <= 0.5 => PaceStatus::Done,
                Some(_) => PaceStatus::Coasting,
                None => PaceStatus::Standby,
            }
        };

        let headline_advice = build_provider_headline(
            five_hour_metrics.as_ref(),
            weekly_metrics.as_ref(),
            sessions_needed,
            usable_sessions,
            five_hour_fill_pct_per_session,
            session_bottleneck,
            start_session_now,
        );

        // Optional monthly subscription cost -> estimated USD at risk this cycle.
        let monthly_cost = cfg
            .monthly_plan_cost_usd
            .get(&provider)
            .copied()
            .filter(|v| *v > 0.0);

        let at_risk_usd = monthly_cost.and_then(|cost| {
            if let Some(wk) = &weekly_metrics {
                if !wk.is_standby {
                    let weekly_value = cost / 4.33;
                    return Some(round2(weekly_value * (wk.remaining_percent / 100.0)));
                }
            }
            if let Some(fh) = &five_hour_metrics {
                if !fh.is_standby {
                    let daily_value = cost / 30.0;
                    return Some(round2(daily_value * (fh.remaining_percent / 100.0)));
                }
            }
            None
        });

        providers.push(ProviderPacePlan {
            provider,
            provider_label,
            is_big_three,
            big_three_group,
            driving_window_id: driving.map(|d| d.window_id.clone()),
            driving_window_kind: driving.map(|d| d.window_kind),
            five_hour: five_hour_metrics,
            weekly: weekly_metrics,
            target_pct_per_active_hour,
            target_pct_per_day,
            headline_advice,
            recommended_minutes_per_hour: round1(load_fraction * 60.0),
            load_fraction: round2(load_fraction),
            pace_status,
            five_hour_to_weekly_ratio: ratio_k,
            ratio_is_calibrated,
            sessions_needed_for_weekly: sessions_needed,
            usable_sessions_remaining: usable_sessions,
            five_hour_fill_pct_per_session,
            session_bottleneck,
            start_session_now,
            monthly_plan_cost_usd: monthly_cost,
            at_risk_usd_this_cycle: at_risk_usd,
        });
    }

    // Sort: Weekly-capped providers by urgency/crunch first, then rolling-5H-only providers.
    providers.sort_by(|a, b| {
        let rank = |p: &ProviderPacePlan| -> u8 {
            if p.session_bottleneck || p.pace_status == PaceStatus::OverCapacity {
                4
            } else if p.pace_status == PaceStatus::Push || p.start_session_now {
                3
            } else if p.weekly.is_some() {
                2
            } else {
                1
            }
        };
        rank(b)
            .cmp(&rank(a))
            .then_with(|| {
                b.five_hour_fill_pct_per_session
                    .unwrap_or(0.0)
                    .partial_cmp(&a.five_hour_fill_pct_per_session.unwrap_or(0.0))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| {
                b.target_pct_per_day
                    .partial_cmp(&a.target_pct_per_day)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| a.provider_label.cmp(&b.provider_label))
    });

    let total_load_fraction = round2(providers.iter().map(|p| p.load_fraction).sum::<f64>());
    let total_minutes_per_hour = round1(total_load_fraction * 60.0);

    let (hero_headline, hero_subtext) = build_hero_guidance(&providers);

    PacerSummary {
        active_hours_per_day,
        active_schedule_label,
        is_currently_active_hour,
        hero_headline,
        hero_subtext,
        total_load_fraction,
        total_minutes_per_hour,
        parallel_threads_needed: total_load_fraction,
        calibrated_provider_count,
        providers,
    }
}

fn build_provider_headline(
    fh: Option<&WindowPaceMetrics>,
    wk: Option<&WindowPaceMetrics>,
    sessions_needed: Option<f64>,
    usable_sessions: Option<f64>,
    fill_pct_per_session: Option<f64>,
    session_bottleneck: bool,
    start_session_now: bool,
) -> String {
    // 1. Weekly-capped provider (Claude, OpenAI, etc.) — the weekly cutoff is the real finish line!
    if let Some(w) = wk {
        if !w.is_standby {
            if w.remaining_percent <= 0.5 {
                return "Weekly limit 100% used — you got every drop out of this week!".to_string();
            }

            let pct = w.remaining_percent.round() as u32;

            // Crunch case: 5-hour speed bump will strand weekly quota unless you go heavy NOW.
            if session_bottleneck || fill_pct_per_session.is_some_and(|f| f >= 85.0) {
                let slots = usable_sessions.unwrap_or(1.0).max(1.0);
                return format!(
                    "Crunch time: {pct}% left with ~{slots:.0} five-hour slots before weekly reset. Go heavy in the next 5 hours so the 5-hour cap doesn't block you from finishing the week."
                );
            }

            // Need to kick off a 5-hour session so the clock starts rolling.
            if start_session_now {
                let fill = fill_pct_per_session.unwrap_or(70.0).min(100.0).round() as u32;
                return format!(
                    "Start a 5-hour session soon and aim to use ~{fill}% of it. You need ~{:.0}%/day (~{:.1}%/hr) to hit 0% by weekly reset.",
                    w.target_pct_per_day, w.target_pct_per_active_hour
                );
            }

            // Normal weekly pacing: tell them the daily/hourly goal + how hard to hit each 5H slot.
            if let (Some(fill), Some(needed)) = (fill_pct_per_session, sessions_needed) {
                let fill_clamped = fill.min(100.0).round() as u32;
                return format!(
                    "Aim for ~{:.0}%/day (~{:.1}%/hr) to hit 0% by weekly reset — about {fill_clamped}% of a 5-hour session (~{needed:.0} full sessions left).",
                    w.target_pct_per_day, w.target_pct_per_active_hour
                );
            }

            return format!(
                "Aim for ~{:.0}% per day (~{:.1}% per working hour) to hit 0% left before weekly reset.",
                w.target_pct_per_day, w.target_pct_per_active_hour
            );
        }
    }

    // 2. Rolling 5-hour only provider (e.g. Google / Antigravity without a weekly cap).
    if let Some(f) = fh {
        if !f.is_standby && f.remaining_percent > 1.0 {
            return format!(
                "Rolling 5-hour limit (no weekly cap) — {}% available right now. Use freely whenever you want.",
                f.remaining_percent.round() as u32
            );
        }
    }

    "Ready when you are — no active weekly countdown.".to_string()
}

fn build_hero_guidance(providers: &[ProviderPacePlan]) -> (String, String) {
    if providers.is_empty() {
        return (
            "No active quotas yet".to_string(),
            "Connect CodexBar or switch to Mock mode in Adapter to track your weekly finish line.".to_string(),
        );
    }

    // 1. Weekly crunch: a provider where you MUST do heavy usage in the next 5-hour slot
    //    or the 5-hour speed bump will prevent you from finishing the week.
    let crunch: Vec<&ProviderPacePlan> = providers
        .iter()
        .filter(|p| {
            p.weekly.is_some()
                && (p.session_bottleneck
                    || p.five_hour_fill_pct_per_session.is_some_and(|f| f >= 85.0))
        })
        .collect();

    if !crunch.is_empty() {
        let names: Vec<String> = crunch
            .iter()
            .map(|p| p.big_three_group.clone().unwrap_or_else(|| p.provider_label.clone()))
            .collect();
        let headline = match names.as_slice() {
            [a] => format!("Go heavy on {a} in the next 5 hours"),
            [a, b] => format!("Go heavy on {a} & {b} in the next 5 hours"),
            _ => "Weekly crunch — go heavy this 5-hour session".to_string(),
        };

        let details: Vec<String> = crunch
            .iter()
            .filter_map(|p| {
                let wk = p.weekly.as_ref()?;
                let name = p.big_three_group.as_deref().unwrap_or(&p.provider_label);
                let slots = p.usable_sessions_remaining.unwrap_or(1.0).max(1.0);
                Some(format!(
                    "{name} has {}% weekly left with ~{slots:.0} five-hour slots left",
                    wk.remaining_percent.round() as u32
                ))
            })
            .collect();

        return (
            headline,
            format!(
                "{}. Fill this 5-hour session now so you don't get blocked later.",
                details.join(" · ")
            ),
        );
    }

    // 2. Behind on weekly pace (needs >55% of each 5H slot or needs to start a session).
    let behind: Vec<&ProviderPacePlan> = providers
        .iter()
        .filter(|p| {
            p.weekly.is_some() && (p.pace_status == PaceStatus::Push || p.start_session_now)
        })
        .collect();

    if !behind.is_empty() {
        let names: Vec<String> = behind
            .iter()
            .map(|p| p.big_three_group.clone().unwrap_or_else(|| p.provider_label.clone()))
            .collect();
        let headline = match names.as_slice() {
            [a] => format!("Lean into {a} today to hit 0% this week"),
            [a, b] => format!("Lean into {a} & {b} today to hit 0% this week"),
            _ => "Pick up the pace to finish the week at 0%".to_string(),
        };
        return (
            headline,
            "Your 5-hour limits reset on their own — focus on hitting the daily % goals below before weekly reset.".to_string(),
        );
    }

    (
        "On track for 0% left this week".to_string(),
        "No 5-hour crunch right now. Follow the daily & hourly % targets below to get 100% out of each week.".to_string(),
    )
}

fn evaluate_window_pace<Tz: TimeZone>(
    w: &QuotaWindow,
    cfg: &PacerConfig,
    now_local: &DateTime<Tz>,
    tz: &Tz,
    observed_velocity: Option<f64>,
    calibration_samples: u32,
) -> WindowPaceMetrics
where
    Tz::Offset: Copy,
{
    let default_velocity = match w.window_kind {
        WindowKind::FiveHour => DEFAULT_FIVE_HOUR_VELOCITY,
        WindowKind::Weekly => DEFAULT_WEEKLY_VELOCITY,
    };
    let effective_velocity = observed_velocity.unwrap_or(default_velocity);
    let is_calibrated = observed_velocity.is_some();

    let start_h = cfg.active_start_hour.min(23);
    let end_h = cfg.active_end_hour.clamp(start_h + 1, 24);
    let active_hours_per_day = (end_h - start_h) as f64;

    // Detect untouched sliding 5-hour placeholders (0% used with ~full 5h remaining).
    let is_untouched_five_hour = w.window_kind == WindowKind::FiveHour
        && w.used_percent <= 0.5
        && w.seconds_until_reset
            .is_some_and(|s| s >= (i64::from(w.window_minutes) * 60) - 600);

    if w.is_standby || w.resets_at.is_none() || is_untouched_five_hour {
        return WindowPaceMetrics {
            window_id: w.id.clone(),
            window_kind: w.window_kind,
            window_label: w.window_label.clone(),
            remaining_percent: w.remaining_percent,
            active_hours_left: 0.0,
            wall_hours_left: 0.0,
            used_wall_clock_fallback: false,
            target_pct_per_active_hour: 0.0,
            target_pct_per_day: 0.0,
            observed_pct_per_active_hour: observed_velocity,
            effective_pct_per_active_hour: effective_velocity,
            is_calibrated,
            calibration_samples,
            estimated_work_hours_left: round1(w.remaining_percent / effective_velocity),
            pace_multiplier: 0.0,
            pace_status: PaceStatus::Standby,
            is_standby: true,
        };
    }

    let resets_local = w.resets_at.unwrap().with_timezone(tz);
    let wall_secs = (resets_local.clone() - now_local.clone()).num_seconds().max(0);
    let wall_hours_left = (wall_secs as f64) / 3600.0;

    if w.remaining_percent <= 0.5 || wall_secs <= 0 {
        return WindowPaceMetrics {
            window_id: w.id.clone(),
            window_kind: w.window_kind,
            window_label: w.window_label.clone(),
            remaining_percent: w.remaining_percent,
            active_hours_left: round2(wall_hours_left),
            wall_hours_left: round2(wall_hours_left),
            used_wall_clock_fallback: false,
            target_pct_per_active_hour: 0.0,
            target_pct_per_day: 0.0,
            observed_pct_per_active_hour: observed_velocity,
            effective_pct_per_active_hour: effective_velocity,
            is_calibrated,
            calibration_samples,
            estimated_work_hours_left: 0.0,
            pace_multiplier: 0.0,
            pace_status: PaceStatus::Done,
            is_standby: false,
        };
    }

    let scheduled_active_hours =
        compute_active_hours_between(now_local.clone(), resets_local, cfg);

    // If the user is actively working outside their configured schedule (so scheduled overlap is ~0),
    // gracefully fall back to wall-clock remaining hours rather than dividing by zero.
    let (active_hours_left, used_wall_clock_fallback) = if scheduled_active_hours < (5.0 / 60.0) {
        (wall_hours_left.max(1.0 / 60.0), true)
    } else {
        (scheduled_active_hours, false)
    };

    let target_pct_per_active_hour = round1(w.remaining_percent / active_hours_left);
    let target_pct_per_day = round1((target_pct_per_active_hour * active_hours_per_day).min(w.remaining_percent));
    let estimated_work_hours_left = round1(w.remaining_percent / effective_velocity);
    let pace_multiplier = round2(target_pct_per_active_hour / effective_velocity);

    let pace_status = if pace_multiplier <= 0.70 {
        PaceStatus::Coasting
    } else if pace_multiplier <= 1.20 {
        PaceStatus::OnPace
    } else if pace_multiplier <= 2.00 {
        PaceStatus::Push
    } else {
        PaceStatus::OverCapacity
    };

    WindowPaceMetrics {
        window_id: w.id.clone(),
        window_kind: w.window_kind,
        window_label: w.window_label.clone(),
        remaining_percent: w.remaining_percent,
        active_hours_left: round2(active_hours_left),
        wall_hours_left: round2(wall_hours_left),
        used_wall_clock_fallback,
        target_pct_per_active_hour,
        target_pct_per_day,
        observed_pct_per_active_hour: observed_velocity,
        effective_pct_per_active_hour: effective_velocity,
        is_calibrated,
        calibration_samples,
        estimated_work_hours_left,
        pace_multiplier,
        pace_status,
        is_standby: false,
    }
}

pub fn big_three_label(provider: &str) -> Option<String> {
    match provider.to_ascii_lowercase().as_str() {
        "claude" => Some("Claude".to_string()),
        "codex" | "openai" => Some("OpenAI".to_string()),
        "antigravity" | "gemini" => Some("Google".to_string()),
        _ => None,
    }
}

fn median(values: &mut [f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mid = values.len() / 2;
    if values.len() % 2 == 1 {
        Some(values[mid])
    } else {
        Some((values[mid - 1] + values[mid]) / 2.0)
    }
}

fn round1(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

fn round2(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codexbar::HistorySamplePoint;
    use crate::models::{NudgeState, RawQuotaWindow};
    use crate::scoring;
    use chrono::{Duration, FixedOffset};

    fn dt_utc(y: i32, m: u32, d: u32, h: u32, min: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(y, m, d, h, min, 0).unwrap()
    }

    #[test]
    fn active_hours_counts_exact_daily_overlap_and_skips_weekends_when_configured() {
        let tz = FixedOffset::east_opt(0).unwrap();
        // Friday 2026-12-18 14:00 to Monday 2026-12-21 14:00 (72 wall-clock hours)
        let start = tz.with_ymd_and_hms(2026, 12, 18, 14, 0, 0).unwrap();
        let end = tz.with_ymd_and_hms(2026, 12, 21, 14, 0, 0).unwrap();

        let daily_cfg = PacerConfig {
            active_start_hour: 9,
            active_end_hour: 18,
            include_weekends: true,
            monthly_plan_cost_usd: HashMap::new(),
        };
        // Fri 14-18 (4h) + Sat 9-18 (9h) + Sun 9-18 (9h) + Mon 9-14 (5h) = 27h
        assert!((compute_active_hours_between(start, end, &daily_cfg) - 27.0).abs() < 0.01);

        let weekday_cfg = PacerConfig {
            include_weekends: false,
            ..daily_cfg
        };
        // Fri 14-18 (4h) + Mon 9-14 (5h) = 9h
        assert!((compute_active_hours_between(start, end, &weekday_cfg) - 9.0).abs() < 0.01);
    }

    #[test]
    fn after_hours_five_hour_window_falls_back_cleanly_to_wall_clock() {
        let tz = FixedOffset::east_opt(0).unwrap();
        let now = tz.with_ymd_and_hms(2026, 12, 21, 22, 0, 0).unwrap(); // 10 PM
        let cfg = PacerConfig {
            active_start_hour: 9,
            active_end_hour: 18,
            include_weekends: true,
            monthly_plan_cost_usd: HashMap::new(),
        };
        let raw = RawQuotaWindow {
            id: "claude:5h".to_string(),
            provider: "claude".to_string(),
            provider_label: "Claude".to_string(),
            window_label: "5-Hour Session".to_string(),
            window_kind: WindowKind::FiveHour,
            window_minutes: 300,
            used_percent: 40.0,
            resets_at: Some((now + Duration::hours(3)).with_timezone(&Utc)),
            reset_description: None,
            updated_at: Some(now.with_timezone(&Utc)),
            source_kind: "test".to_string(),
        };
        let win = scoring::evaluate_window(&raw, now.with_timezone(&Utc), &NudgeState::default());
        let summary = build_pacer_summary_in_tz(&[win], &cfg, &HashMap::new(), now);
        let fh = summary.providers[0].five_hour.as_ref().unwrap();
        assert!(fh.used_wall_clock_fallback);
        assert!((fh.active_hours_left - 3.0).abs() < 0.05);
        assert!((fh.target_pct_per_active_hour - 20.0).abs() < 0.2);
    }

    #[test]
    fn calibrates_velocity_and_coupling_ratio_from_history() {
        let t0 = dt_utc(2026, 12, 20, 10, 0);
        let resets_5h = t0 + Duration::hours(5);
        let resets_7d = t0 + Duration::days(7);

        // Burn 30% of 5H over 1 hour (30%/hr) while Weekly moves 6% (so k = 20% weekly per full 5H)
        let fh_series = ProviderHistorySeries {
            provider: "claude".to_string(),
            window_kind: WindowKind::FiveHour,
            points: vec![
                HistorySamplePoint { captured_at: t0, resets_at: Some(resets_5h), used_percent: 10.0 },
                HistorySamplePoint { captured_at: t0 + Duration::minutes(20), resets_at: Some(resets_5h), used_percent: 20.0 },
                HistorySamplePoint { captured_at: t0 + Duration::minutes(40), resets_at: Some(resets_5h), used_percent: 30.0 },
                HistorySamplePoint { captured_at: t0 + Duration::minutes(60), resets_at: Some(resets_5h), used_percent: 40.0 },
            ],
        };
        let wk_series = ProviderHistorySeries {
            provider: "claude".to_string(),
            window_kind: WindowKind::Weekly,
            points: vec![
                HistorySamplePoint { captured_at: t0, resets_at: Some(resets_7d), used_percent: 10.0 },
                HistorySamplePoint { captured_at: t0 + Duration::minutes(20), resets_at: Some(resets_7d), used_percent: 12.0 },
                HistorySamplePoint { captured_at: t0 + Duration::minutes(40), resets_at: Some(resets_7d), used_percent: 14.0 },
                HistorySamplePoint { captured_at: t0 + Duration::minutes(60), resets_at: Some(resets_7d), used_percent: 16.0 },
            ],
        };

        let cal_map = calibrate_from_history(&[fh_series, wk_series]);
        let cal = cal_map.get("claude").expect("claude calibration");
        assert!((cal.five_hour_velocity.unwrap() - 30.0).abs() < 0.5);
        assert!((cal.weekly_velocity.unwrap() - 6.0).abs() < 0.2);
        assert!((cal.five_hour_to_weekly_ratio.unwrap() - 20.0).abs() < 0.5);
    }

    #[test]
    fn detects_weekly_session_bottleneck_and_start_session_now() {
        let tz = FixedOffset::east_opt(0).unwrap();
        let now = tz.with_ymd_and_hms(2026, 12, 21, 9, 0, 0).unwrap();
        let cfg = PacerConfig {
            active_start_hour: 9,
            active_end_hour: 18,
            include_weekends: true,
            monthly_plan_cost_usd: HashMap::new(),
        };

        // 5H is standby; Weekly has 80% left with only 18 active hours left (2 days)
        // With k = 15%, needs 5.3 sessions, only ~4.0 usable sessions left -> bottleneck + start_session_now!
        let fh_raw = RawQuotaWindow {
            id: "claude:5h".to_string(),
            provider: "claude".to_string(),
            provider_label: "Claude".to_string(),
            window_label: "5-Hour Session".to_string(),
            window_kind: WindowKind::FiveHour,
            window_minutes: 300,
            used_percent: 0.0,
            resets_at: None,
            reset_description: None,
            updated_at: Some(now.with_timezone(&Utc)),
            source_kind: "test".to_string(),
        };
        let wk_raw = RawQuotaWindow {
            id: "claude:weekly".to_string(),
            provider: "claude".to_string(),
            provider_label: "Claude".to_string(),
            window_label: "Weekly Limit".to_string(),
            window_kind: WindowKind::Weekly,
            window_minutes: 10080,
            used_percent: 20.0,
            resets_at: Some((now + Duration::hours(48)).with_timezone(&Utc)),
            reset_description: None,
            updated_at: Some(now.with_timezone(&Utc)),
            source_kind: "test".to_string(),
        };

        let w1 = scoring::evaluate_window(&fh_raw, now.with_timezone(&Utc), &NudgeState::default());
        let w2 = scoring::evaluate_window(&wk_raw, now.with_timezone(&Utc), &NudgeState::default());
        let summary = build_pacer_summary_in_tz(&[w1, w2], &cfg, &HashMap::new(), now);
        let plan = &summary.providers[0];
        assert!(plan.session_bottleneck);
        assert!(plan.start_session_now);
        assert!(plan.sessions_needed_for_weekly.unwrap() > plan.usable_sessions_remaining.unwrap());
        assert!(plan.five_hour_fill_pct_per_session.unwrap() > 100.0);
        assert!(summary.hero_headline.contains("Go heavy on Claude"));
    }

    #[test]
    fn fifty_percent_weekly_with_one_day_left_triggers_five_hour_crunch() {
        let tz = FixedOffset::east_opt(0).unwrap();
        let now = tz.with_ymd_and_hms(2026, 12, 21, 9, 0, 0).unwrap();
        let cfg = PacerConfig {
            active_start_hour: 9,
            active_end_hour: 18,
            include_weekends: true,
            monthly_plan_cost_usd: HashMap::new(),
        };

        // 50% weekly left with 1 day (9 active hours = ~2 five-hour slots) remaining
        let fh_raw = RawQuotaWindow {
            id: "codex:5h".to_string(),
            provider: "codex".to_string(),
            provider_label: "Codex".to_string(),
            window_label: "5-Hour Session".to_string(),
            window_kind: WindowKind::FiveHour,
            window_minutes: 300,
            used_percent: 10.0,
            resets_at: Some((now + Duration::hours(4)).with_timezone(&Utc)),
            reset_description: None,
            updated_at: Some(now.with_timezone(&Utc)),
            source_kind: "test".to_string(),
        };
        let wk_raw = RawQuotaWindow {
            id: "codex:weekly".to_string(),
            provider: "codex".to_string(),
            provider_label: "Codex".to_string(),
            window_label: "Weekly Limit".to_string(),
            window_kind: WindowKind::Weekly,
            window_minutes: 10080,
            used_percent: 50.0,
            resets_at: Some((now + Duration::hours(24)).with_timezone(&Utc)),
            reset_description: None,
            updated_at: Some(now.with_timezone(&Utc)),
            source_kind: "test".to_string(),
        };

        let w1 = scoring::evaluate_window(&fh_raw, now.with_timezone(&Utc), &NudgeState::default());
        let w2 = scoring::evaluate_window(&wk_raw, now.with_timezone(&Utc), &NudgeState::default());
        let summary = build_pacer_summary_in_tz(&[w1, w2], &cfg, &HashMap::new(), now);
        let plan = &summary.providers[0];
        assert!(plan.session_bottleneck);
        assert_eq!(plan.pace_status, PaceStatus::OverCapacity);
        assert!(summary.hero_headline.contains("Go heavy on OpenAI in the next 5 hours"));
    }
}
