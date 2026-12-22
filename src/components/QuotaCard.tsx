import { BellOff, Clock, RotateCcw } from "lucide-react";
import {
  computeLiveSecondsLeft,
  formatCompactCountdown,
  formatLiveCountdown,
  formatRequiredBurn,
  formatResetClock,
  urgencyTagLabel,
  windowKindBadge,
} from "../lib/format";
import type { QuotaWindow } from "../lib/types";

interface QuotaCardProps {
  window: QuotaWindow;
  rank: number;
  nowMs: number;
  onSnooze: (windowId: string) => void;
  onDismissCycle: (windowId: string, resetsAtIso: string) => void;
  onResetNudge: (windowId: string) => void;
}

export function QuotaCard({
  window: w,
  rank,
  nowMs,
  onSnooze,
  onDismissCycle,
  onResetNudge,
}: QuotaCardProps) {
  const liveSecs = computeLiveSecondsLeft(w.resetsAt, nowMs);
  const snoozeSecs = w.snoozedUntil
    ? computeLiveSecondsLeft(w.snoozedUntil, nowMs)
    : null;
  const isSnoozed = snoozeSecs !== null && snoozeSecs > 0;

  const isExpiring = w.urgencyTag === "EXPIRING";
  const isUseIt = w.urgencyTag === "USE_IT";

  const leftRuleColor = isExpiring
    ? "var(--accent-red)"
    : isUseIt
      ? "var(--accent-blue)"
      : "var(--border)";

  const fillColor = isExpiring
    ? "var(--accent-red)"
    : isUseIt
      ? "var(--accent-blue)"
      : "var(--ink-secondary)";

  const tagStyle = isExpiring
    ? {
        color: "var(--accent-red-ink)",
        borderColor: "var(--accent-red)",
        backgroundColor: "var(--accent-red-tint)",
      }
    : isUseIt
      ? {
          color: "var(--accent-blue-ink)",
          borderColor: "var(--accent-blue)",
          backgroundColor: "var(--accent-blue-tint)",
        }
      : {
          color: "var(--ink-muted)",
          borderColor: "var(--border)",
          backgroundColor: "transparent",
        };

  return (
    <article
      className="border transition-colors"
      style={{
        backgroundColor: "var(--bg-elevated)",
        borderColor: "var(--border)",
        borderLeft: `3px solid ${leftRuleColor}`,
      }}
    >
      {/* Header row */}
      <div
        className="flex items-center justify-between border-b px-3 py-2"
        style={{ borderColor: "var(--border)" }}
      >
        <div className="flex min-w-0 items-center gap-2">
          <span
            className="font-mono-tabular text-[10px]"
            style={{ color: "var(--ink-muted)" }}
          >
            {String(rank).padStart(2, "0")}
          </span>
          <h3 className="font-editorial truncate text-[12px] font-semibold uppercase tracking-[0.06em]">
            {w.providerLabel}
          </h3>
          <span
            className="font-mono-tabular border px-1 py-0.5 text-[9px] uppercase tracking-[0.06em]"
            style={{
              borderColor: "var(--border)",
              color: "var(--ink-secondary)",
            }}
          >
            {windowKindBadge(w.windowKind)}
          </span>
          <span
            className="truncate text-[11px]"
            style={{ color: "var(--ink-muted)" }}
          >
            {w.windowLabel}
          </span>
        </div>

        <div className="ml-2 flex shrink-0 items-center gap-2">
          <span
            className="font-mono-tabular text-[10px]"
            style={{ color: "var(--ink-muted)" }}
            title="Waste-risk urgency score (0-100)"
          >
            RISK {String(w.urgencyScore).padStart(2, "0")}
          </span>
          <span
            className="font-mono-tabular border px-1.5 py-0.5 text-[9px] font-semibold tracking-[0.08em]"
            style={tagStyle}
          >
            {urgencyTagLabel(w.urgencyTag)}
          </span>
        </div>
      </div>

      {/* Metrics grid */}
      <div className="px-3 py-2.5">
        <div className="flex items-baseline justify-between gap-2">
          <div className="flex items-baseline gap-2">
            <span
              className="font-mono-tabular text-[22px] font-semibold leading-none tracking-[-0.02em]"
              style={{
                color: isExpiring ? "var(--accent-red-ink)" : "var(--ink)",
              }}
            >
              {w.remainingPercent.toFixed(0)}%
            </span>
            <span
              className="font-mono-tabular text-[10px] uppercase tracking-[0.05em]"
              style={{ color: "var(--ink-muted)" }}
            >
              LEFT ({w.usedPercent.toFixed(0)}% USED)
            </span>
          </div>

          <div className="text-right">
            <div
              className="font-mono-tabular text-[14px] font-medium leading-none"
              style={{
                color: isExpiring ? "var(--accent-red-ink)" : "var(--ink)",
              }}
            >
              {formatLiveCountdown(liveSecs)}
            </div>
            <div
              className="font-mono-tabular mt-1 text-[10px]"
              style={{ color: "var(--ink-muted)" }}
            >
              {w.isStandby ? "Standby" : `Resets ${formatResetClock(w.resetsAt)}`}
            </div>
          </div>
        </div>

        {/* Hairline capacity bar — highlights remaining unburned capacity at risk */}
        <div
          className="mt-2.5 h-2 w-full border p-[1px]"
          style={{
            borderColor: "var(--border)",
            backgroundColor: "var(--bg)",
          }}
          role="progressbar"
          aria-valuenow={Math.round(w.remainingPercent)}
          aria-valuemin={0}
          aria-valuemax={100}
          aria-label={`${w.providerLabel} ${w.windowLabel} remaining capacity`}
        >
          <div
            className="h-full transition-[width] duration-300"
            style={{
              width: `${Math.max(0, Math.min(100, w.remainingPercent))}%`,
              backgroundColor: fillColor,
            }}
          />
        </div>

        {/* Footer: burn rate pace + quiet nudge actions */}
        <div className="mt-2 flex items-center justify-between gap-2">
          <span
            className="font-mono-tabular truncate text-[10px]"
            style={{ color: "var(--ink-secondary)" }}
          >
            {formatRequiredBurn(w, liveSecs)}
          </span>

          {!w.isStandby && w.resetsAt && (
            <div className="flex shrink-0 items-center gap-1">
              {w.dismissedForCycle ? (
                <button
                  type="button"
                  onClick={() => onResetNudge(w.id)}
                  className="font-mono-tabular flex items-center gap-1 border px-1.5 py-0.5 text-[9px] uppercase tracking-[0.05em]"
                  style={{
                    borderColor: "var(--border)",
                    color: "var(--ink-muted)",
                  }}
                  title="Restore alerts for this cycle"
                >
                  <RotateCcw size={10} />
                  <span>DISMISSED</span>
                </button>
              ) : isSnoozed ? (
                <button
                  type="button"
                  onClick={() => onResetNudge(w.id)}
                  className="font-mono-tabular flex items-center gap-1 border px-1.5 py-0.5 text-[9px] uppercase tracking-[0.05em]"
                  style={{
                    borderColor: "var(--accent-blue)",
                    color: "var(--accent-blue-ink)",
                    backgroundColor: "var(--accent-blue-tint)",
                  }}
                  title="Click to cancel snooze"
                >
                  <Clock size={10} />
                  <span>SNOOZED {formatCompactCountdown(snoozeSecs)}</span>
                </button>
              ) : (
                <>
                  <button
                    type="button"
                    onClick={() => onSnooze(w.id)}
                    className="font-mono-tabular flex items-center gap-1 border px-1.5 py-0.5 text-[9px] uppercase tracking-[0.05em] hover:opacity-80"
                    style={{
                      borderColor: "var(--border)",
                      color: "var(--ink-secondary)",
                    }}
                    title="Silence alerts for this model for 1 hour"
                  >
                    <Clock size={10} />
                    <span>1H</span>
                  </button>
                  <button
                    type="button"
                    onClick={() => onDismissCycle(w.id, w.resetsAt!)}
                    className="font-mono-tabular flex items-center gap-1 border px-1.5 py-0.5 text-[9px] uppercase tracking-[0.05em] hover:opacity-80"
                    style={{
                      borderColor: "var(--border)",
                      color: "var(--ink-secondary)",
                    }}
                    title="Dismiss alerts until this window resets"
                  >
                    <BellOff size={10} />
                    <span>CYCLE</span>
                  </button>
                </>
              )}
            </div>
          )}
        </div>
      </div>
    </article>
  );
}
