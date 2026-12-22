import { useMemo, useState } from "react";
import { Trash2 } from "lucide-react";
import {
  formatHistoryDate,
  shortProviderCode,
  windowKindBadge,
} from "../lib/format";
import type { CycleHistoryEntry } from "../lib/types";

interface HistoryViewProps {
  entries: CycleHistoryEntry[];
  onClearHistory: () => Promise<void>;
}

export function HistoryView({ entries, onClearHistory }: HistoryViewProps) {
  const [confirmClear, setConfirmClear] = useState(false);

  const stats = useMemo(() => {
    if (entries.length === 0) {
      return { avgBurned: 0, avgExpired: 0, total: 0, weeklyCount: 0 };
    }
    const sumBurn = entries.reduce((acc, e) => acc + e.burnedPercent, 0);
    const sumExp = entries.reduce((acc, e) => acc + e.expiredUnusedPercent, 0);
    const weeklyCount = entries.filter((e) => e.windowKind === "weekly").length;
    return {
      avgBurned: sumBurn / entries.length,
      avgExpired: sumExp / entries.length,
      total: entries.length,
      weeklyCount,
    };
  }, [entries]);

  const recentStrip = useMemo(() => entries.slice(0, 14).reverse(), [entries]);

  return (
    <div className="space-y-3">
      {/* Section Header */}
      <div className="flex items-center justify-between">
        <span
          className="font-mono-tabular text-[10px] uppercase tracking-[0.1em]"
          style={{ color: "var(--ink-muted)" }}
        >
          02 / SAVED VS EXPIRED LEDGER
        </span>

        {entries.length > 0 && (
          <div className="flex items-center gap-1">
            {confirmClear ? (
              <>
                <button
                  type="button"
                  onClick={async () => {
                    await onClearHistory();
                    setConfirmClear(false);
                  }}
                  className="font-mono-tabular border px-1.5 py-0.5 text-[9px] uppercase"
                  style={{
                    borderColor: "var(--accent-red)",
                    color: "var(--accent-red-ink)",
                    backgroundColor: "var(--accent-red-tint)",
                  }}
                >
                  CONFIRM CLEAR
                </button>
                <button
                  type="button"
                  onClick={() => setConfirmClear(false)}
                  className="font-mono-tabular border px-1.5 py-0.5 text-[9px] uppercase"
                  style={{
                    borderColor: "var(--border)",
                    color: "var(--ink-secondary)",
                  }}
                >
                  CANCEL
                </button>
              </>
            ) : (
              <button
                type="button"
                onClick={() => setConfirmClear(true)}
                className="font-mono-tabular flex items-center gap-1 border px-1.5 py-0.5 text-[9px] uppercase"
                style={{
                  borderColor: "var(--border)",
                  color: "var(--ink-muted)",
                }}
              >
                <Trash2 size={10} />
                <span>CLEAR</span>
              </button>
            )}
          </div>
        )}
      </div>

      {/* 3-col hairline KPI strip */}
      <div
        className="grid grid-cols-3 border"
        style={{
          borderColor: "var(--border)",
          backgroundColor: "var(--bg-elevated)",
        }}
      >
        <div className="border-r p-2.5" style={{ borderColor: "var(--border)" }}>
          <div
            className="font-mono-tabular text-[9px] uppercase tracking-[0.08em]"
            style={{ color: "var(--ink-muted)" }}
          >
            AVG BURNED
          </div>
          <div
            className="font-mono-tabular mt-1 text-[18px] font-semibold"
            style={{ color: "var(--accent-blue-ink)" }}
          >
            {stats.avgBurned.toFixed(0)}%
          </div>
        </div>

        <div className="border-r p-2.5" style={{ borderColor: "var(--border)" }}>
          <div
            className="font-mono-tabular text-[9px] uppercase tracking-[0.08em]"
            style={{ color: "var(--ink-muted)" }}
          >
            AVG EXPIRED
          </div>
          <div
            className="font-mono-tabular mt-1 text-[18px] font-semibold"
            style={{
              color:
                stats.avgExpired >= 50
                  ? "var(--accent-red-ink)"
                  : "var(--ink)",
            }}
          >
            {stats.avgExpired.toFixed(0)}%
          </div>
        </div>

        <div className="p-2.5">
          <div
            className="font-mono-tabular text-[9px] uppercase tracking-[0.08em]"
            style={{ color: "var(--ink-muted)" }}
          >
            CYCLES
          </div>
          <div className="font-mono-tabular mt-1 text-[18px] font-semibold">
            {stats.total}
          </div>
        </div>
      </div>

      {/* Visual stacked bar strip */}
      {recentStrip.length > 0 && (
        <div
          className="border p-2.5"
          style={{
            borderColor: "var(--border)",
            backgroundColor: "var(--bg-elevated)",
          }}
        >
          <div className="mb-2 flex items-center justify-between">
            <span
              className="font-mono-tabular text-[9px] uppercase tracking-[0.08em]"
              style={{ color: "var(--ink-muted)" }}
            >
              RECENT RESET CYCLES (OLDEST → NEWEST)
            </span>
            <div className="flex items-center gap-2.5 font-mono-tabular text-[9px]">
              <span className="flex items-center gap-1" style={{ color: "var(--accent-blue-ink)" }}>
                <span
                  className="inline-block h-2 w-2"
                  style={{ backgroundColor: "var(--accent-blue)" }}
                />
                BURNED
              </span>
              <span className="flex items-center gap-1" style={{ color: "var(--accent-red-ink)" }}>
                <span
                  className="inline-block h-2 w-2"
                  style={{ backgroundColor: "var(--accent-red)" }}
                />
                WASTED
              </span>
            </div>
          </div>

          <div className="flex h-16 items-end gap-1">
            {recentStrip.map((entry) => {
              const burnedH = Math.max(0, Math.min(100, entry.burnedPercent));
              const wastedH = Math.max(0, 100 - burnedH);
              return (
                <div
                  key={entry.id}
                  className="flex h-full flex-1 flex-col border"
                  style={{ borderColor: "var(--border)" }}
                  title={`${entry.providerLabel} ${windowKindBadge(entry.windowKind)} · ${formatHistoryDate(entry.resetsAt)} — Burned ${entry.burnedPercent.toFixed(0)}%, Expired ${entry.expiredUnusedPercent.toFixed(0)}%`}
                >
                  <div
                    style={{
                      height: `${wastedH}%`,
                      backgroundColor: "var(--accent-red-tint)",
                      borderBottom:
                        burnedH > 0 && wastedH > 0
                          ? "1px solid var(--accent-red)"
                          : "none",
                    }}
                  />
                  <div
                    style={{
                      height: `${burnedH}%`,
                      backgroundColor: "var(--accent-blue)",
                    }}
                  />
                </div>
              );
            })}
          </div>
        </div>
      )}

      {/* Cycle Ledger Table */}
      {entries.length === 0 ? (
        <div
          className="border p-4 text-center"
          style={{
            borderColor: "var(--border)",
            backgroundColor: "var(--bg-elevated)",
          }}
        >
          <p className="font-mono-tabular text-[11px]" style={{ color: "var(--ink-secondary)" }}>
            NO COMPLETED RESET CYCLES LOGGED YET
          </p>
          <p className="mt-1 text-[11px]" style={{ color: "var(--ink-muted)" }}>
            Burnrate automatically logs burned vs. expired capacity whenever a 5-hour or weekly
            window rolls over.
          </p>
        </div>
      ) : (
        <div
          className="border"
          style={{
            borderColor: "var(--border)",
            backgroundColor: "var(--bg-elevated)",
          }}
        >
          <div
            className="grid grid-cols-[1.4fr_1fr_0.5fr_0.8fr_0.8fr] border-b px-2.5 py-1.5 font-mono-tabular text-[9px] uppercase tracking-[0.08em]"
            style={{
              borderColor: "var(--border)",
              color: "var(--ink-muted)",
            }}
          >
            <span>RESET AT</span>
            <span>MODEL</span>
            <span>WIN</span>
            <span className="text-right">BURNED</span>
            <span className="text-right">EXPIRED</span>
          </div>

          <div className="divide-y" style={{ borderColor: "var(--border)" }}>
            {entries.slice(0, 40).map((entry) => (
              <div
                key={entry.id}
                className="grid grid-cols-[1.4fr_1fr_0.5fr_0.8fr_0.8fr] items-center px-2.5 py-1.5 font-mono-tabular text-[11px]"
                style={{ borderColor: "var(--border)" }}
              >
                <span style={{ color: "var(--ink-secondary)" }}>
                  {formatHistoryDate(entry.resetsAt)}
                </span>
                <span className="truncate font-medium">
                  {shortProviderCode(entry.provider)}
                </span>
                <span style={{ color: "var(--ink-muted)" }}>
                  {windowKindBadge(entry.windowKind)}
                </span>
                <span
                  className="text-right font-medium"
                  style={{ color: "var(--accent-blue-ink)" }}
                >
                  {entry.burnedPercent.toFixed(0)}%
                </span>
                <span
                  className="text-right font-medium"
                  style={{
                    color:
                      entry.expiredUnusedPercent >= 50
                        ? "var(--accent-red-ink)"
                        : "var(--ink-secondary)",
                  }}
                >
                  {entry.expiredUnusedPercent.toFixed(0)}%
                </span>
              </div>
            ))}
          </div>
        </div>
      )}
    </div>
  );
}
