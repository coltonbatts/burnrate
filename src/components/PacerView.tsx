import { useState } from "react";
import {
  AlertTriangle,
  ArrowUpRight,
  Clock,
  DollarSign,
  Play,
  SlidersHorizontal,
  Target,
} from "lucide-react";
import {
  formatActiveHours,
  formatHourLabel,
  paceStatusLabel,
} from "../lib/format";
import type {
  AppConfig,
  PaceStatus,
  PacerSummary,
  ProviderPacePlan,
  WindowPaceMetrics,
} from "../lib/types";
import { getProviderBrand, ProviderIcon } from "./ProviderBrand";

interface PacerViewProps {
  pacer: PacerSummary | null;
  config: AppConfig;
  onUpdateConfig: (next: AppConfig) => void;
  onFocusProvider: (provider: string) => void;
}

function getPaceStatusColors(status: PaceStatus) {
  switch (status) {
    case "over_capacity":
      return {
        ink: "var(--accent-red-ink)",
        border: "var(--accent-red)",
        tint: "var(--accent-red-tint)",
      };
    case "push":
      return {
        ink: "var(--accent-amber-ink)",
        border: "var(--accent-amber)",
        tint: "var(--accent-amber-tint)",
      };
    case "on_pace":
    case "coasting":
    case "done":
      return {
        ink: "var(--accent-green-ink)",
        border: "var(--accent-green)",
        tint: "var(--accent-green-tint)",
      };
    case "standby":
      return {
        ink: "var(--ink-muted)",
        border: "var(--border)",
        tint: "var(--bg-inset)",
      };
  }
}

function formatHourlyRate(rate: number): string {
  return rate >= 10 ? `~${Math.round(rate)}%/hr` : `~${rate.toFixed(1)}%/hr`;
}

function formatDailyRate(rate: number): string {
  return rate >= 10 ? `~${Math.round(rate)}%/day` : `~${rate.toFixed(1)}%/day`;
}

function WeeklyGoalRow({
  metrics,
  isCrunch,
}: {
  metrics: WindowPaceMetrics;
  isCrunch: boolean;
}) {
  const colors = isCrunch
    ? getPaceStatusColors("over_capacity")
    : getPaceStatusColors(metrics.paceStatus);

  return (
    <div
      className="flex items-center justify-between gap-2 rounded-xl border px-2.5 py-2"
      style={{
        borderColor: isCrunch ? colors.border : "var(--border)",
        backgroundColor: isCrunch ? colors.tint : "var(--bg-inset)",
      }}
    >
      <div className="min-w-0">
        <div className="flex items-center gap-1.5">
          <span
            className="font-mono-tabular rounded-full px-1.5 py-0.5 text-[8.5px] font-bold uppercase tracking-[0.04em]"
            style={{
              backgroundColor: "var(--bg-elevated)",
              color: "var(--ink-secondary)",
            }}
          >
            Weekly Cutoff
          </span>
          <span
            className="font-mono-tabular text-[11px] font-bold"
            style={{ color: isCrunch ? colors.ink : "var(--ink)" }}
          >
            {Math.round(metrics.remainingPercent)}% left
          </span>
        </div>
        <div
          className="mt-0.5 text-[10px]"
          style={{ color: "var(--ink-muted)" }}
        >
          {metrics.remainingPercent <= 0.5
            ? "100% used — nothing expiring!"
            : `${formatActiveHours(metrics.activeHoursLeft)} work time left before reset`}
        </div>
      </div>

      <div className="shrink-0 text-right">
        {metrics.remainingPercent <= 0.5 ? (
          <div
            className="font-mono-tabular text-[11px] font-bold"
            style={{ color: "var(--accent-green-ink)" }}
          >
            0% left
          </div>
        ) : (
          <>
            <div
              className="font-mono-tabular text-[12px] font-bold leading-tight"
              style={{ color: isCrunch ? colors.ink : "var(--ink)" }}
            >
              {formatDailyRate(metrics.targetPctPerDay)}
            </div>
            <div
              className="font-mono-tabular text-[9.5px]"
              style={{ color: "var(--ink-muted)" }}
            >
              {formatHourlyRate(metrics.targetPctPerActiveHour)}
            </div>
          </>
        )}
      </div>
    </div>
  );
}

function FiveHourGateRow({
  metrics,
  hasWeekly,
  fillPctPerSession,
  isCrunch,
}: {
  metrics: WindowPaceMetrics;
  hasWeekly: boolean;
  fillPctPerSession: number | null;
  isCrunch: boolean;
}) {
  const usedPct = Math.round(100 - metrics.remainingPercent);

  let rightTitle: string;
  let rightSub: string;

  if (!hasWeekly) {
    rightTitle = `${Math.round(metrics.remainingPercent)}% available`;
    rightSub = metrics.isStandby
      ? "Ready to start"
      : `Refreshes in ${formatActiveHours(metrics.wallHoursLeft)}`;
  } else if (isCrunch) {
    rightTitle = "Max out this 5H!";
    rightSub = metrics.isStandby
      ? "Start now"
      : `${usedPct}% used · ${formatActiveHours(metrics.wallHoursLeft)} left`;
  } else if (fillPctPerSession !== null) {
    rightTitle = `Use ~${Math.min(100, Math.round(fillPctPerSession))}% / slot`;
    rightSub = metrics.isStandby
      ? "Ready when you are"
      : `${usedPct}% used · resets in ${formatActiveHours(metrics.wallHoursLeft)}`;
  } else {
    rightTitle = metrics.isStandby ? "Ready" : `${usedPct}% used`;
    rightSub = metrics.isStandby
      ? "Starts on next prompt"
      : `Resets in ${formatActiveHours(metrics.wallHoursLeft)}`;
  }

  return (
    <div
      className="flex items-center justify-between gap-2 rounded-xl border px-2.5 py-2"
      style={{
        borderColor: isCrunch ? "var(--accent-amber)" : "var(--border)",
        backgroundColor: isCrunch ? "var(--accent-amber-tint)" : "var(--bg-inset)",
      }}
    >
      <div className="min-w-0">
        <div className="flex items-center gap-1.5">
          <span
            className="font-mono-tabular rounded-full px-1.5 py-0.5 text-[8.5px] font-bold uppercase tracking-[0.04em]"
            style={{
              backgroundColor: "var(--bg-elevated)",
              color: "var(--ink-secondary)",
            }}
          >
            {hasWeekly ? "5-Hour Gate" : "Rolling 5-Hour"}
          </span>
          <span
            className="text-[10.5px] font-medium"
            style={{ color: "var(--ink-secondary)" }}
          >
            {hasWeekly ? "Session pace" : "No weekly cap"}
          </span>
        </div>
        <div
          className="mt-0.5 text-[10px]"
          style={{ color: "var(--ink-muted)" }}
        >
          {rightSub}
        </div>
      </div>

      <div className="shrink-0 text-right">
        <div
          className="font-mono-tabular text-[11.5px] font-bold"
          style={{
            color: isCrunch
              ? "var(--accent-amber-ink)"
              : metrics.isStandby && !hasWeekly
                ? "var(--ink-muted)"
                : "var(--ink)",
          }}
        >
          {rightTitle}
        </div>
      </div>
    </div>
  );
}

function ProviderPaceCard({
  plan,
  onFocusProvider,
}: {
  plan: ProviderPacePlan;
  onFocusProvider: (provider: string) => void;
}) {
  const brand = getProviderBrand(plan.provider);
  const statusColors = getPaceStatusColors(plan.paceStatus);
  const hasWeekly = Boolean(plan.weekly && !plan.weekly.isStandby);
  const isCrunch =
    hasWeekly &&
    (plan.sessionBottleneck ||
      (plan.fiveHourFillPctPerSession !== null &&
        plan.fiveHourFillPctPerSession >= 85));

  return (
    <article
      className="glass-card relative overflow-hidden rounded-[18px] border"
      style={{
        borderColor: isCrunch ? "var(--accent-red)" : brand.headerBorder,
      }}
    >
      <div
        aria-hidden="true"
        className="pointer-events-none absolute inset-0"
        style={{ background: brand.ambientGlow }}
      />
      <div
        aria-hidden="true"
        className="relative h-[2.5px] w-full opacity-90"
        style={{ background: brand.topBarBackground }}
      />

      <div className="relative p-3">
        {/* Header: Provider + Clear Status Pill */}
        <div className="flex items-center justify-between gap-2">
          <button
            type="button"
            onClick={() => onFocusProvider(plan.provider)}
            title={`Click to open ${plan.providerLabel}`}
            className="group flex min-w-0 cursor-pointer items-center gap-2 text-left transition-opacity hover:opacity-85"
          >
            <span
              className="flex h-6 w-6 shrink-0 items-center justify-center rounded-lg border"
              style={{
                background: brand.iconBg,
                borderColor: brand.iconBorder,
                boxShadow: brand.iconGlow,
              }}
            >
              <ProviderIcon provider={plan.provider} size={13} />
            </span>
            <div className="flex min-w-0 items-center gap-1.5">
              <span
                className="font-editorial truncate text-[12.5px] font-bold"
                style={{ color: "var(--ink)" }}
              >
                {plan.providerLabel}
              </span>
              {plan.bigThreeGroup && (
                <span
                  className="font-mono-tabular shrink-0 rounded-full px-1.5 py-0.5 text-[8px] font-semibold uppercase tracking-[0.05em]"
                  style={{
                    backgroundColor: brand.headerBg,
                    color: brand.accentInk,
                  }}
                >
                  {plan.bigThreeGroup}
                </span>
              )}
              <ArrowUpRight
                size={10}
                className="shrink-0 opacity-0 transition-opacity group-hover:opacity-75"
                style={{ color: "var(--ink-secondary)" }}
              />
            </div>
          </button>

          <span
            className="font-mono-tabular shrink-0 rounded-full border px-2 py-0.5 text-[8.5px] font-semibold tracking-[0.05em]"
            style={{
              color: statusColors.ink,
              borderColor: statusColors.border,
              backgroundColor: statusColors.tint,
            }}
          >
            {isCrunch
              ? "5H CRUNCH"
              : !hasWeekly
                ? "ROLLING 5H"
                : paceStatusLabel(plan.paceStatus)}
          </span>
        </div>

        {/* Plain-English Weekly-First Instruction */}
        <p
          className="mt-2 text-[11px] leading-[1.45]"
          style={{
            color: isCrunch ? "var(--accent-red-ink)" : "var(--ink-secondary)",
          }}
        >
          {plan.headlineAdvice}
        </p>

        {/* Weekly Cutoff FIRST, then 5-Hour Gate */}
        <div className="mt-2.5 space-y-1.5">
          {plan.weekly && !plan.weekly.isStandby && (
            <WeeklyGoalRow metrics={plan.weekly} isCrunch={isCrunch} />
          )}
          {plan.fiveHour && (
            <FiveHourGateRow
              metrics={plan.fiveHour}
              hasWeekly={hasWeekly}
              fillPctPerSession={plan.fiveHourFillPctPerSession}
              isCrunch={isCrunch}
            />
          )}
        </div>

        {/* Actionable Footer Pills */}
        {(plan.startSessionNow ||
          plan.sessionBottleneck ||
          (plan.sessionsNeededForWeekly !== null &&
            plan.usableSessionsRemaining !== null) ||
          (plan.atRiskUsdThisCycle !== null &&
            plan.atRiskUsdThisCycle > 0.25)) && (
          <div className="mt-2 flex flex-wrap items-center gap-1.5">
            {plan.sessionBottleneck && (
              <span
                className="inline-flex items-center gap-1 rounded-full border px-2 py-0.5 text-[9.5px] font-semibold"
                style={{
                  borderColor: "var(--accent-red)",
                  backgroundColor: "var(--accent-red-tint)",
                  color: "var(--accent-red-ink)",
                }}
              >
                <AlertTriangle size={9} />
                5H limit will block you if you wait
              </span>
            )}

            {plan.startSessionNow && (
              <span
                className="inline-flex items-center gap-1 rounded-full border px-2 py-0.5 text-[9.5px] font-semibold"
                style={{
                  borderColor: "var(--accent-amber)",
                  backgroundColor: "var(--accent-amber-tint)",
                  color: "var(--accent-amber-ink)",
                }}
              >
                <Play size={8} />
                Send a prompt to start a 5H slot
              </span>
            )}

            {plan.sessionsNeededForWeekly !== null &&
              plan.usableSessionsRemaining !== null && (
                <span
                  className="rounded-full px-2 py-0.5 text-[9.5px]"
                  style={{
                    backgroundColor: "var(--bg-inset)",
                    color: "var(--ink-muted)",
                  }}
                >
                  ~{Math.ceil(plan.sessionsNeededForWeekly)} sessions needed · ~
                  {Math.max(1, Math.floor(plan.usableSessionsRemaining))} slots left
                </span>
              )}

            {plan.atRiskUsdThisCycle !== null &&
              plan.atRiskUsdThisCycle > 0.25 && (
                <span
                  className="font-mono-tabular inline-flex items-center gap-0.5 rounded-full px-2 py-0.5 text-[9.5px] font-semibold"
                  style={{
                    backgroundColor: "var(--bg-inset)",
                    color: "var(--ink-secondary)",
                  }}
                >
                  <DollarSign size={9} />
                  {plan.atRiskUsdThisCycle.toFixed(2)} unused
                </span>
              )}
          </div>
        )}
      </div>
    </article>
  );
}

const HOUR_OPTIONS = Array.from({ length: 24 }, (_, i) => i);
const END_HOUR_OPTIONS = Array.from({ length: 24 }, (_, i) => i + 1);

function getProviderQuickGoal(plan: ProviderPacePlan): {
  primary: string;
  secondary: string;
  urgent: boolean;
} {
  const hasWeekly = Boolean(plan.weekly && !plan.weekly.isStandby);
  const isCrunch =
    hasWeekly &&
    (plan.sessionBottleneck ||
      (plan.fiveHourFillPctPerSession !== null &&
        plan.fiveHourFillPctPerSession >= 85));

  if (hasWeekly && plan.weekly) {
    if (plan.weekly.remainingPercent <= 0.5) {
      return { primary: "0% left", secondary: "Week done!", urgent: false };
    }
    if (isCrunch) {
      return {
        primary: "Max 5H now",
        secondary: `${Math.round(plan.weekly.remainingPercent)}% wk left`,
        urgent: true,
      };
    }
    return {
      primary: formatDailyRate(plan.weekly.targetPctPerDay),
      secondary: `${Math.round(plan.weekly.remainingPercent)}% wk left`,
      urgent: false,
    };
  }

  if (plan.fiveHour && !plan.fiveHour.isStandby) {
    return {
      primary: `${Math.round(plan.fiveHour.remainingPercent)}% avail`,
      secondary: "Rolling 5H",
      urgent: false,
    };
  }

  return { primary: "Ready", secondary: "Idle", urgent: false };
}

export function PacerView({
  pacer,
  config,
  onUpdateConfig,
  onFocusProvider,
}: PacerViewProps) {
  const [showSchedule, setShowSchedule] = useState(false);

  const pacerCfg = config.pacerConfig;

  const updatePacerConfig = (patch: Partial<typeof pacerCfg>) => {
    const next = { ...pacerCfg, ...patch };
    if (next.activeEndHour <= next.activeStartHour) {
      next.activeEndHour = Math.min(24, next.activeStartHour + 1);
    }
    onUpdateConfig({ ...config, pacerConfig: next });
  };

  const updateProviderCost = (provider: string, raw: string) => {
    const val = Number.parseFloat(raw);
    const nextCosts = { ...pacerCfg.monthlyPlanCostUsd };
    if (!Number.isFinite(val) || val <= 0) {
      delete nextCosts[provider];
    } else {
      nextCosts[provider] = val;
    }
    updatePacerConfig({ monthlyPlanCostUsd: nextCosts });
  };

  const providers = pacer?.providers ?? [];
  const hasCrunch = providers.some(
    (p) =>
      p.weekly &&
      !p.weekly.isStandby &&
      (p.sessionBottleneck ||
        (p.fiveHourFillPctPerSession !== null &&
          p.fiveHourFillPctPerSession >= 85)),
  );

  return (
    <div className="space-y-3">
      {/* Top Hero Card: Weekly Finish Line */}
      <section
        className="glass-card rounded-[20px] border p-3.5"
        style={{
          borderColor: hasCrunch ? "var(--accent-red)" : "var(--border)",
        }}
      >
        <div className="flex items-start justify-between gap-2">
          <div className="min-w-0">
            <div className="flex items-center gap-1.5">
              <Target
                size={12}
                style={{
                  color: hasCrunch
                    ? "var(--accent-red-ink)"
                    : "var(--accent-green-ink)",
                }}
              />
              <span
                className="font-mono-tabular text-[9px] font-semibold uppercase tracking-[0.08em]"
                style={{ color: "var(--ink-muted)" }}
              >
                Weekly Finish Line · Goal: 0% Left
              </span>
            </div>
            <h2
              className="font-editorial mt-1 text-[15px] font-bold leading-snug tracking-[-0.01em]"
              style={{
                color: hasCrunch ? "var(--accent-red-ink)" : "var(--ink)",
              }}
            >
              {pacer?.heroHeadline ?? "Checking your weekly goals…"}
            </h2>
            <p
              className="mt-1 text-[11px] leading-[1.45]"
              style={{ color: "var(--ink-secondary)" }}
            >
              {pacer?.heroSubtext ?? ""}
            </p>
          </div>

          <button
            type="button"
            onClick={() => setShowSchedule((v) => !v)}
            className="glass-btn font-mono-tabular flex shrink-0 items-center gap-1 rounded-full px-2.5 py-1 text-[9px] font-semibold"
            style={{
              color: showSchedule
                ? "var(--accent-blue-ink)"
                : "var(--ink-secondary)",
              borderColor: showSchedule
                ? "var(--accent-blue)"
                : "var(--border)",
              backgroundColor: showSchedule
                ? "var(--accent-blue-tint)"
                : "var(--bg-elevated)",
            }}
            title="Set the hours you normally work each day"
          >
            <SlidersHorizontal size={10} />
            <span>My Hours</span>
          </button>
        </div>

        {/* Big-Three At-a-Glance Strip */}
        {providers.length > 0 && (
          <div className="mt-3 grid grid-cols-3 gap-1.5">
            {providers.slice(0, 3).map((p) => {
              const brand = getProviderBrand(p.provider);
              const quick = getProviderQuickGoal(p);
              return (
                <button
                  key={p.provider}
                  type="button"
                  onClick={() => onFocusProvider(p.provider)}
                  className="cursor-pointer rounded-xl border p-2 text-left transition-opacity hover:opacity-85"
                  style={{
                    borderColor: quick.urgent
                      ? "var(--accent-red)"
                      : brand.headerBorder,
                    backgroundColor: quick.urgent
                      ? "var(--accent-red-tint)"
                      : "var(--bg-inset)",
                  }}
                >
                  <div className="flex items-center gap-1">
                    <span
                      className="h-2 w-2 shrink-0 rounded-full"
                      style={{ background: brand.accent }}
                    />
                    <span
                      className="truncate text-[10px] font-semibold"
                      style={{ color: "var(--ink-secondary)" }}
                    >
                      {p.bigThreeGroup ?? p.providerLabel}
                    </span>
                  </div>
                  <div
                    className="font-mono-tabular mt-1 text-[12px] font-bold leading-tight"
                    style={{
                      color: quick.urgent
                        ? "var(--accent-red-ink)"
                        : "var(--ink)",
                    }}
                  >
                    {quick.primary}
                  </div>
                  <div
                    className="font-mono-tabular mt-0.5 truncate text-[9px]"
                    style={{ color: "var(--ink-muted)" }}
                  >
                    {quick.secondary}
                  </div>
                </button>
              );
            })}
          </div>
        )}

        {/* Active Hours Meta Footer */}
        <div
          className="mt-2.5 flex items-center justify-between gap-2 border-t pt-2 text-[10px]"
          style={{ borderColor: "var(--border)", color: "var(--ink-muted)" }}
        >
          <span className="flex items-center gap-1">
            <Clock size={10} />
            Based on {formatHourLabel(pacerCfg.activeStartHour)}–
            {formatHourLabel(pacerCfg.activeEndHour)}{" "}
            {pacerCfg.includeWeekends ? "every day" : "Mon–Fri"}
          </span>
          <span className="font-mono-tabular text-[9.5px]">
            {pacerCfg.activeEndHour - pacerCfg.activeStartHour} hrs/day
          </span>
        </div>

        {/* Collapsible My Hours + Optional Plan Cost Editor */}
        {showSchedule && (
          <div
            className="mt-2.5 space-y-2.5 border-t pt-2.5"
            style={{ borderColor: "var(--border)" }}
          >
            <div className="flex flex-wrap items-center gap-1.5">
              {[
                { label: "9–6 Daily", start: 9, end: 18, wknd: true },
                { label: "9–6 Mon–Fri", start: 9, end: 18, wknd: false },
                { label: "8 AM–10 PM", start: 8, end: 22, wknd: true },
                { label: "All day", start: 0, end: 24, wknd: true },
              ].map((preset) => {
                const isSelected =
                  pacerCfg.activeStartHour === preset.start &&
                  pacerCfg.activeEndHour === preset.end &&
                  pacerCfg.includeWeekends === preset.wknd;
                return (
                  <button
                    key={preset.label}
                    type="button"
                    onClick={() =>
                      updatePacerConfig({
                        activeStartHour: preset.start,
                        activeEndHour: preset.end,
                        includeWeekends: preset.wknd,
                      })
                    }
                    className="rounded-full border px-2 py-0.5 text-[9.5px] font-semibold transition-colors"
                    style={{
                      borderColor: isSelected
                        ? "var(--accent-blue)"
                        : "var(--border)",
                      backgroundColor: isSelected
                        ? "var(--accent-blue-tint)"
                        : "var(--bg-inset)",
                      color: isSelected
                        ? "var(--accent-blue-ink)"
                        : "var(--ink-secondary)",
                    }}
                  >
                    {preset.label}
                  </button>
                );
              })}
            </div>

            <div className="grid grid-cols-3 gap-2">
              <label className="block">
                <span
                  className="block text-[9px] font-medium"
                  style={{ color: "var(--ink-muted)" }}
                >
                  Start of day
                </span>
                <select
                  value={pacerCfg.activeStartHour}
                  onChange={(e) =>
                    updatePacerConfig({
                      activeStartHour: Number(e.target.value),
                    })
                  }
                  className="font-mono-tabular mt-0.5 w-full rounded-lg border px-2 py-1 text-[10px]"
                  style={{
                    borderColor: "var(--border)",
                    backgroundColor: "var(--bg-elevated)",
                    color: "var(--ink)",
                  }}
                >
                  {HOUR_OPTIONS.map((h) => (
                    <option key={h} value={h}>
                      {formatHourLabel(h)}
                    </option>
                  ))}
                </select>
              </label>

              <label className="block">
                <span
                  className="block text-[9px] font-medium"
                  style={{ color: "var(--ink-muted)" }}
                >
                  End of day
                </span>
                <select
                  value={pacerCfg.activeEndHour}
                  onChange={(e) =>
                    updatePacerConfig({
                      activeEndHour: Number(e.target.value),
                    })
                  }
                  className="font-mono-tabular mt-0.5 w-full rounded-lg border px-2 py-1 text-[10px]"
                  style={{
                    borderColor: "var(--border)",
                    backgroundColor: "var(--bg-elevated)",
                    color: "var(--ink)",
                  }}
                >
                  {END_HOUR_OPTIONS.filter(
                    (h) => h > pacerCfg.activeStartHour,
                  ).map((h) => (
                    <option key={h} value={h}>
                      {formatHourLabel(h)}
                    </option>
                  ))}
                </select>
              </label>

              <label className="block">
                <span
                  className="block text-[9px] font-medium"
                  style={{ color: "var(--ink-muted)" }}
                >
                  Days
                </span>
                <button
                  type="button"
                  onClick={() =>
                    updatePacerConfig({
                      includeWeekends: !pacerCfg.includeWeekends,
                    })
                  }
                  className="mt-0.5 w-full rounded-lg border px-2 py-1 text-[10px] font-semibold"
                  style={{
                    borderColor: "var(--border)",
                    backgroundColor: "var(--bg-elevated)",
                    color: "var(--ink)",
                  }}
                >
                  {pacerCfg.includeWeekends ? "Every day" : "Mon–Fri"}
                </button>
              </label>
            </div>

            {providers.length > 0 && (
              <div>
                <span
                  className="block text-[9px] font-medium"
                  style={{ color: "var(--ink-muted)" }}
                >
                  Optional monthly cost (shows unused $ left this week)
                </span>
                <div className="mt-1 grid grid-cols-3 gap-1.5">
                  {providers.slice(0, 6).map((p) => (
                    <label
                      key={p.provider}
                      className="flex items-center gap-1 rounded-lg border px-2 py-1"
                      style={{
                        borderColor: "var(--border)",
                        backgroundColor: "var(--bg-inset)",
                      }}
                    >
                      <span
                        className="truncate text-[9.5px]"
                        style={{ color: "var(--ink-secondary)" }}
                      >
                        {p.bigThreeGroup ?? p.providerLabel}
                      </span>
                      <input
                        type="number"
                        min={0}
                        step={5}
                        placeholder="$"
                        value={pacerCfg.monthlyPlanCostUsd[p.provider] ?? ""}
                        onChange={(e) =>
                          updateProviderCost(p.provider, e.target.value)
                        }
                        className="font-mono-tabular w-full min-w-0 bg-transparent text-right text-[10px] font-semibold"
                        style={{ color: "var(--ink)" }}
                      />
                    </label>
                  ))}
                </div>
              </div>
            )}
          </div>
        )}
      </section>

      {/* Per-Provider Breakdown */}
      {providers.length > 0 ? (
        <div className="space-y-2.5">
          {providers.map((plan) => (
            <ProviderPaceCard
              key={plan.provider}
              plan={plan}
              onFocusProvider={onFocusProvider}
            />
          ))}
        </div>
      ) : (
        <div
          className="glass-card rounded-[20px] border p-5 text-center"
          style={{ borderColor: "var(--border)" }}
        >
          <p
            className="text-[11px] font-semibold"
            style={{ color: "var(--ink-secondary)" }}
          >
            No active quotas yet
          </p>
          <p className="mt-1 text-[11px]" style={{ color: "var(--ink-muted)" }}>
            Sync CodexBar or turn on Mock mode in Adapter to see your weekly finish line.
          </p>
        </div>
      )}
    </div>
  );
}
