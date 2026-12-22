import { ArrowUpRight, BellOff, Clock, RotateCcw } from "lucide-react";
import {
  computeLiveSecondsLeft,
  formatCompactCountdown,
  formatLiveCountdown,
  formatRelativeAge,
  formatRequiredBurn,
  formatResetClock,
  urgencyTagLabel,
} from "../lib/format";
import type {
  QuotaWindow,
  UrgencyTag,
  WindowPaceMetrics,
} from "../lib/types";
import {
  getProviderBrand,
  ProviderIcon,
  type ProviderBrandTheme,
} from "./ProviderBrand";

export interface ProviderGroup {
  provider: string;
  providerLabel: string;
  fiveHour: QuotaWindow | null;
  weekly: QuotaWindow | null;
  extras: QuotaWindow[];
  highestUrgencyScore: number;
  highestUrgencyTag: UrgencyTag;
  soonestResetSecs: number | null;
  freshestUpdatedAt: string | null;
}

interface ProviderQuotaCardProps {
  group: ProviderGroup;
  rank: number;
  nowMs: number;
  paceByWindowId?: Map<string, WindowPaceMetrics>;
  onSnooze: (windowId: string) => void;
  onDismissCycle: (windowId: string, resetsAtIso: string) => void;
  onResetNudge: (windowId: string) => void;
  onFocusProvider: (provider: string) => void;
}

function getUrgencyColors(tag: UrgencyTag, brand: ProviderBrandTheme) {
  if (tag === "EXPIRING") {
    return {
      fill: "linear-gradient(90deg, #dc2626 0%, #f87171 100%)",
      barGlow: "0 0 14px -1px rgba(239, 68, 68, 0.55)",
      ink: "var(--accent-red-ink)",
      border: "var(--accent-red)",
      tint: "var(--accent-red-tint)",
      timeBar: "var(--accent-red)",
    };
  }
  if (tag === "USE_IT") {
    return {
      fill: "linear-gradient(90deg, #d97706 0%, #fbbf24 100%)",
      barGlow: "0 0 12px -1px rgba(245, 158, 11, 0.48)",
      ink: "var(--accent-amber-ink)",
      border: "var(--accent-amber)",
      tint: "var(--accent-amber-tint)",
      timeBar: "var(--accent-amber)",
    };
  }
  return {
    fill: brand.safeBarFill,
    barGlow: brand.safeBarGlow,
    ink: brand.safePctInk,
    border: brand.headerBorder,
    tint: brand.headerBg,
    timeBar: "var(--accent-blue)",
  };
}

interface WindowRowProps {
  window: QuotaWindow;
  pace?: WindowPaceMetrics;
  brand: ProviderBrandTheme;
  nowMs: number;
  isFirstRow: boolean;
  onSnooze: (windowId: string) => void;
  onDismissCycle: (windowId: string, resetsAtIso: string) => void;
  onResetNudge: (windowId: string) => void;
}

function WindowRow({
  window: w,
  pace,
  brand,
  nowMs,
  isFirstRow,
  onSnooze,
  onDismissCycle,
  onResetNudge,
}: WindowRowProps) {
  const liveSecs = computeLiveSecondsLeft(w.resetsAt, nowMs);
  const snoozeSecs = w.snoozedUntil
    ? computeLiveSecondsLeft(w.snoozedUntil, nowMs)
    : null;
  const isSnoozed = snoozeSecs !== null && snoozeSecs > 0;

  const isFiveHour = w.windowKind === "five_hour";
  const isExpiring = w.urgencyTag === "EXPIRING";
  const isUseIt = w.urgencyTag === "USE_IT";
  const colors = getUrgencyColors(w.urgencyTag, brand);

  const horizonTitle = isFiveHour ? "5-Hour Session" : "Weekly Limit";
  const customSubLabel =
    w.windowLabel &&
    !["5-hour session", "weekly limit", "5-hour", "weekly", "session"].includes(
      w.windowLabel.toLowerCase(),
    )
      ? w.windowLabel
      : null;

  // Compact frosted standby strip
  if (w.isStandby) {
    return (
      <div
        className="flex items-center justify-between gap-2 px-3.5 py-2.5"
        style={{
          borderTop: isFirstRow ? "none" : "1px solid var(--border)",
        }}
      >
        <div className="flex min-w-0 items-center gap-2">
          <span
            className="font-mono-tabular shrink-0 rounded-full border px-2 py-0.5 text-[9px] font-semibold tracking-[0.04em]"
            style={{
              borderColor: "var(--border)",
              color: "var(--ink-muted)",
              backgroundColor: "var(--bg-inset)",
            }}
          >
            {isFiveHour ? "5H" : "7D"}
          </span>
          <span
            className="truncate text-[11px] font-medium"
            style={{ color: "var(--ink-secondary)" }}
          >
            {horizonTitle}
          </span>
          <span
            className="font-mono-tabular text-[11px] font-semibold"
            style={{ color: brand.safePctInk }}
          >
            {Math.round(w.remainingPercent)}% left
          </span>
        </div>
        <span
          className="font-mono-tabular shrink-0 rounded-full px-2 py-0.5 text-[9px] font-medium uppercase tracking-[0.04em]"
          style={{
            backgroundColor: "var(--bg-inset)",
            color: "var(--ink-muted)",
          }}
        >
          Standby
        </span>
      </div>
    );
  }

  const totalWindowSecs = Math.max(w.windowMinutes * 60, 60);
  const timeLeftPct =
    liveSecs !== null
      ? Math.max(0, Math.min(100, (liveSecs / totalWindowSecs) * 100))
      : 0;

  // 5 equal 1-hour divisions for 5H windows; 7 equal 1-day divisions for 7D windows
  const segments = isFiveHour ? 5 : 7;
  const tickPositions = Array.from(
    { length: segments - 1 },
    (_, i) => ((i + 1) / segments) * 100,
  );

  return (
    <div
      className="px-3.5 py-3 transition-colors"
      style={{
        borderTop: isFirstRow ? "none" : "1px solid var(--border)",
        backgroundColor: isExpiring
          ? "var(--accent-red-tint)"
          : isUseIt
            ? "var(--accent-amber-tint)"
            : "transparent",
      }}
    >
      {/* Row 1: Pill Horizon Badge + Live Countdown */}
      <div className="flex items-center justify-between gap-2">
        <div className="flex min-w-0 items-center gap-1.5">
          <span
            className="font-mono-tabular shrink-0 rounded-full border px-2 py-0.5 text-[9px] font-bold tracking-[0.05em]"
            style={
              isFiveHour
                ? {
                    borderColor: "transparent",
                    background: isExpiring
                      ? "linear-gradient(135deg, #ef4444, #dc2626)"
                      : isUseIt
                        ? "linear-gradient(135deg, #f59e0b, #d97706)"
                        : brand.safeBarFill,
                    color: "#ffffff",
                    boxShadow: isExpiring
                      ? "0 2px 8px rgba(239, 68, 68, 0.35)"
                      : "0 2px 8px rgba(15, 23, 42, 0.12)",
                  }
                : {
                    borderColor: brand.pill7dBorder,
                    backgroundColor: brand.pill7dBg,
                    color: brand.pill7dInk,
                  }
            }
          >
            {isFiveHour ? "5H" : "7D"}
          </span>

          <span
            className="truncate text-[11px] font-semibold tracking-[-0.01em]"
            style={{
              color: isExpiring
                ? "var(--accent-red-ink)"
                : isUseIt
                  ? "var(--accent-amber-ink)"
                  : "var(--ink)",
            }}
          >
            {horizonTitle}
          </span>

          {customSubLabel && (
            <span
              className="truncate text-[10px]"
              style={{ color: "var(--ink-muted)" }}
            >
              · {customSubLabel}
            </span>
          )}

          {(isExpiring || isUseIt) && (
            <span
              className="font-mono-tabular shrink-0 rounded-full border px-1.5 py-0.5 text-[8px] font-semibold tracking-[0.06em]"
              style={{
                color: colors.ink,
                borderColor: colors.border,
                backgroundColor: "var(--bg-elevated)",
              }}
            >
              {urgencyTagLabel(w.urgencyTag)}
            </span>
          )}
        </div>

        <span
          className="font-mono-tabular shrink-0 text-[13px] font-semibold leading-none"
          style={{
            color: isExpiring ? "var(--accent-red-ink)" : "var(--ink)",
          }}
        >
          {formatLiveCountdown(liveSecs)}
        </span>
      </div>

      {/* Row 2: Big Remaining % + Reset Clock */}
      <div className="mt-2 flex items-baseline justify-between gap-2">
        <div className="flex items-baseline gap-1.5">
          <span
            className="font-mono-tabular text-[24px] font-bold leading-none tracking-[-0.03em]"
            style={{ color: colors.ink }}
          >
            {w.remainingPercent.toFixed(0)}%
          </span>
          <span
            className="text-[10px] font-semibold uppercase tracking-[0.04em]"
            style={{ color: "var(--ink-secondary)" }}
          >
            left
          </span>
          <span
            className="font-mono-tabular text-[10px]"
            style={{ color: "var(--ink-muted)" }}
          >
            · {w.usedPercent.toFixed(0)}% used
          </span>
        </div>

        <span
          className="font-mono-tabular text-[10px]"
          style={{ color: "var(--ink-muted)" }}
        >
          Resets {formatResetClock(w.resetsAt)}
        </span>
      </div>

      {/* Row 3: Liquid-Glass Pill Progress Bar with Integrated Time-Marker Needle */}
      <div className="mt-2.5">
        <div
          className="relative h-2.5 w-full rounded-full p-[1.5px]"
          style={{
            backgroundColor: "var(--bg-inset)",
            border: `1px solid ${isExpiring ? "var(--accent-red)" : "var(--border)"}`,
          }}
          role="progressbar"
          aria-valuenow={Math.round(w.remainingPercent)}
          aria-valuemin={0}
          aria-valuemax={100}
          aria-label={`${w.providerLabel} ${horizonTitle} remaining capacity`}
          title={`Quota left: ${w.remainingPercent.toFixed(0)}% · Time left: ${Math.round(timeLeftPct)}% (bar past white needle = burn before reset)`}
        >
          <div className="relative h-full w-full overflow-hidden rounded-full">
            <div
              className="liquid-bar relative h-full rounded-full transition-[width] duration-300"
              style={{
                width: `${Math.max(0, Math.min(100, w.remainingPercent))}%`,
                background: colors.fill,
                boxShadow: colors.barGlow,
              }}
            />
            {tickPositions.map((pct) => (
              <span
                key={pct}
                aria-hidden="true"
                className="pointer-events-none absolute top-0 bottom-0 w-px"
                style={{
                  left: `${pct}%`,
                  backgroundColor: "rgba(255, 255, 255, 0.35)",
                }}
              />
            ))}
          </div>

          {/* Crisp Time-Left Pace Needle */}
          {liveSecs !== null && (
            <span
              aria-hidden="true"
              className="pointer-events-none absolute -top-[2.5px] -bottom-[2.5px] w-[2.5px] -translate-x-1/2 rounded-full transition-[left] duration-500"
              style={{
                left: `${Math.max(2, Math.min(98, timeLeftPct))}%`,
                backgroundColor: "#ffffff",
                boxShadow:
                  "0 0 0 1px rgba(15, 23, 42, 0.5), 0 0 8px rgba(255, 255, 255, 0.9)",
              }}
            />
          )}
        </div>
      </div>

      {/* Row 4: Pace Summary (with Time-Left %) + Floating Pill Action Chips */}
      <div className="mt-2 flex items-center justify-between gap-2">
        <span
          className="font-mono-tabular truncate text-[10px]"
          style={{
            color: isExpiring ? "var(--accent-red-ink)" : "var(--ink-secondary)",
          }}
        >
          {pace && !pace.isStandby && w.remainingPercent > 0.5
            ? w.windowKind === "five_hour" && pace.targetPctPerActiveHour > 60
              ? "Use what you can before reset"
              : w.windowKind === "weekly"
                ? `Goal ~${pace.targetPctPerActiveHour.toFixed(1)}%/hr (~${Math.round(pace.targetPctPerDay)}%/day)`
                : `Goal ~${Math.round(pace.targetPctPerActiveHour)}%/hr`
            : formatRequiredBurn(w, liveSecs)}
          {liveSecs !== null ? ` · ${Math.round(timeLeftPct)}% time` : ""}
        </span>

        {w.resetsAt && (
          <div className="flex shrink-0 items-center gap-1">
            {w.dismissedForCycle ? (
              <button
                type="button"
                onClick={() => onResetNudge(w.id)}
                className="glass-btn font-mono-tabular flex items-center gap-1 rounded-full px-2 py-0.5 text-[9px] font-medium uppercase tracking-[0.04em]"
                style={{ color: "var(--ink-muted)" }}
                title="Restore alerts for this cycle"
              >
                <RotateCcw size={9} />
                <span>Dismissed</span>
              </button>
            ) : isSnoozed ? (
              <button
                type="button"
                onClick={() => onResetNudge(w.id)}
                className="font-mono-tabular flex items-center gap-1 rounded-full border px-2 py-0.5 text-[9px] font-medium uppercase tracking-[0.04em]"
                style={{
                  borderColor: "var(--accent-blue)",
                  color: "var(--accent-blue-ink)",
                  backgroundColor: "var(--accent-blue-tint)",
                }}
                title="Click to cancel snooze"
              >
                <Clock size={9} />
                <span>{formatCompactCountdown(snoozeSecs)}</span>
              </button>
            ) : (
              <>
                <button
                  type="button"
                  onClick={() => onSnooze(w.id)}
                  className="glass-btn font-mono-tabular flex items-center gap-1 rounded-full px-2 py-0.5 text-[9px] font-medium uppercase tracking-[0.04em]"
                  style={{ color: "var(--ink-secondary)" }}
                  title="Silence alerts for this window for 1 hour"
                >
                  <Clock size={9} />
                  <span>1H</span>
                </button>
                <button
                  type="button"
                  onClick={() => onDismissCycle(w.id, w.resetsAt!)}
                  className="glass-btn font-mono-tabular flex items-center gap-1 rounded-full px-2 py-0.5 text-[9px] font-medium uppercase tracking-[0.04em]"
                  style={{ color: "var(--ink-secondary)" }}
                  title="Dismiss alerts until this window resets"
                >
                  <BellOff size={9} />
                  <span>Cycle</span>
                </button>
              </>
            )}
          </div>
        )}
      </div>
    </div>
  );
}

export function ProviderQuotaCard({
  group,
  rank,
  nowMs,
  paceByWindowId,
  onSnooze,
  onDismissCycle,
  onResetNudge,
  onFocusProvider,
}: ProviderQuotaCardProps) {
  const brand = getProviderBrand(group.provider);
  const colors = getUrgencyColors(group.highestUrgencyTag, brand);

  const orderedWindows: QuotaWindow[] = [];
  if (group.fiveHour) orderedWindows.push(group.fiveHour);
  if (group.weekly) orderedWindows.push(group.weekly);
  for (const extra of group.extras) {
    orderedWindows.push(extra);
  }

  const isStale =
    group.freshestUpdatedAt !== null &&
    nowMs - Date.parse(group.freshestUpdatedAt) > 30 * 60 * 1000;

  return (
    <article
      className="glass-card relative overflow-hidden rounded-[20px] border transition-all"
      style={{
        borderColor: brand.headerBorder,
      }}
    >
      {/* Subtle 2028 Ambient Brand Halo inside the Glass Card */}
      <div
        aria-hidden="true"
        className="pointer-events-none absolute inset-0"
        style={{ background: brand.ambientGlow }}
      />

      {/* Luminous Branded Top Edge Accent */}
      <div
        aria-hidden="true"
        className="relative h-[3px] w-full opacity-90"
        style={{ background: brand.topBarBackground }}
      />

      <div className="relative">
        {/* Branded Glass Header (click to open/focus provider app) */}
        <div
          className="flex items-center justify-between border-b px-3.5 py-2.5"
          style={{
            borderColor: "var(--border)",
          }}
        >
          <button
            type="button"
            onClick={() => onFocusProvider(group.provider)}
            title={`Click to open ${group.providerLabel}`}
            className="group/hdr flex min-w-0 cursor-pointer items-center gap-2.5 text-left transition-opacity hover:opacity-85"
          >
            <span
              className="flex h-7 w-7 shrink-0 items-center justify-center rounded-xl border"
              style={{
                background: brand.iconBg,
                borderColor: brand.iconBorder,
                boxShadow: brand.iconGlow,
              }}
            >
              <ProviderIcon provider={group.provider} size={15} />
            </span>

            <div className="min-w-0">
              <div className="flex items-center gap-1.5">
                <h3
                  className="font-editorial truncate text-[13px] font-bold tracking-[-0.01em]"
                  style={{ color: "var(--ink)" }}
                >
                  {group.providerLabel}
                </h3>
                <span
                  className="font-mono-tabular shrink-0 rounded-full px-1.5 py-0.5 text-[8px] font-semibold uppercase tracking-[0.06em]"
                  style={{
                    backgroundColor: brand.headerBg,
                    color: brand.accentInk,
                  }}
                >
                  {brand.brandTag}
                </span>
                <ArrowUpRight
                  size={11}
                  className="shrink-0 opacity-0 transition-opacity duration-150 group-hover/hdr:opacity-75"
                  style={{ color: "var(--ink-secondary)" }}
                />
              </div>

              {isStale && (
                <div
                  className="font-mono-tabular mt-0.5 text-[9px]"
                  style={{ color: "var(--ink-muted)" }}
                  title={`Last CodexBar update: ${formatRelativeAge(group.freshestUpdatedAt, nowMs)}`}
                >
                  Synced {formatRelativeAge(group.freshestUpdatedAt, nowMs)}
                </div>
              )}
            </div>
          </button>

          <div className="ml-2 flex shrink-0 items-center gap-1.5">
            <span
              className="font-mono-tabular text-[9px]"
              style={{ color: "var(--ink-muted)" }}
              title="Rank and highest waste-risk urgency score (0-100)"
            >
              #{String(rank).padStart(2, "0")}
            </span>
            <span
              className="font-mono-tabular rounded-full border px-2 py-0.5 text-[9px] font-semibold tracking-[0.05em]"
              style={{
                color: colors.ink,
                borderColor: colors.border,
                backgroundColor: colors.tint,
              }}
            >
              {urgencyTagLabel(group.highestUrgencyTag)}
            </span>
          </div>
        </div>

        {/* Stacked Horizon Rows (5-Hour Session + Weekly Limit) */}
        <div>
          {orderedWindows.map((win, idx) => (
            <WindowRow
              key={win.id}
              window={win}
              pace={paceByWindowId?.get(win.id)}
              brand={brand}
              nowMs={nowMs}
              isFirstRow={idx === 0}
              onSnooze={onSnooze}
              onDismissCycle={onDismissCycle}
              onResetNudge={onResetNudge}
            />
          ))}
        </div>
      </div>
    </article>
  );
}
