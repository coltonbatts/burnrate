import { useState } from "react";
import { ArrowUpRight, Eye, EyeOff, Maximize2, Moon, Sun } from "lucide-react";
import {
  computeLiveSecondsLeft,
  formatCompactCountdown,
} from "../lib/format";
import type { QuotaWindow, ThemeMode } from "../lib/types";
import { getProviderBrand, ProviderIcon } from "./ProviderBrand";
import type { ProviderGroup } from "./ProviderQuotaCard";

interface SlimHudBarProps {
  groups: ProviderGroup[];
  nowMs: number;
  theme: ThemeMode;
  onExpand: () => void;
  onToggleTheme: () => void;
  onFocusProvider: (provider: string) => void;
}

function getBarVisual(
  w: QuotaWindow | null,
  brandSafeFill: string,
  brandSafeGlow: string,
  brandSafeInk: string,
) {
  if (!w) {
    return {
      fill: brandSafeFill,
      glow: "none",
      ink: "var(--ink-muted)",
      isExpiring: false,
      isUseIt: false,
    };
  }
  if (w.urgencyTag === "EXPIRING") {
    return {
      fill: "linear-gradient(90deg, #dc2626 0%, #f87171 100%)",
      glow: "0 0 14px rgba(239, 68, 68, 0.55)",
      ink: "var(--accent-red-ink)",
      isExpiring: true,
      isUseIt: false,
    };
  }
  if (w.urgencyTag === "USE_IT") {
    return {
      fill: "linear-gradient(90deg, #d97706 0%, #fbbf24 100%)",
      glow: "0 0 12px rgba(245, 158, 11, 0.45)",
      ink: "var(--accent-amber-ink)",
      isExpiring: false,
      isUseIt: true,
    };
  }
  return {
    fill: brandSafeFill,
    glow: brandSafeGlow,
    ink: brandSafeInk,
    isExpiring: false,
    isUseIt: false,
  };
}

function computeTimeLeftPct(w: QuotaWindow, liveSecs: number | null): number | null {
  if (w.isStandby || liveSecs === null) return null;
  const totalSecs = Math.max(w.windowMinutes * 60, 60);
  return Math.max(0, Math.min(100, (liveSecs / totalSecs) * 100));
}

export function SlimHudBar({
  groups,
  nowMs,
  theme,
  onExpand,
  onToggleTheme,
  onFocusProvider,
}: SlimHudBarProps) {
  const [ghostMode, setGhostMode] = useState(true);
  const [hovered, setHovered] = useState(false);

  const hasExpiring = groups.some((g) => g.highestUrgencyTag === "EXPIRING");
  const hasUrgent = groups.some(
    (g) => g.highestUrgencyTag === "EXPIRING" || g.highestUrgencyTag === "USE_IT",
  );

  // Ambient Ghost Mode: softly dims to 56% when all quotas are SAFE,
  // snaps to 100% on hover or whenever any window is USE IT / EXPIRING.
  const shellOpacity = ghostMode && !hasUrgent && !hovered ? 0.56 : 1;

  return (
    <div
      onMouseEnter={() => setHovered(true)}
      onMouseLeave={() => setHovered(false)}
      className="glass-shell group flex h-full w-full flex-col overflow-hidden rounded-[24px] p-3 transition-opacity duration-300 ease-out"
      style={{ opacity: shellOpacity }}
    >
      {/* Whisper-quiet draggable top bar */}
      <div className="mb-2 flex shrink-0 items-center justify-between px-1">
        <div
          data-tauri-drag-region
          className="flex min-w-0 flex-1 cursor-grab items-center gap-2 active:cursor-grabbing"
        >
          <span
            className="h-1.5 w-1.5 rounded-full"
            style={{
              backgroundColor: hasExpiring
                ? "var(--accent-red)"
                : hasUrgent
                  ? "var(--accent-amber)"
                  : "var(--accent-green)",
              boxShadow: hasExpiring
                ? "0 0 8px var(--accent-red)"
                : hasUrgent
                  ? "0 0 8px var(--accent-amber)"
                  : "0 0 8px var(--accent-green)",
            }}
          />
          <span
            className="font-editorial text-[11px] font-semibold tracking-[0.02em]"
            style={{ color: "var(--ink-secondary)" }}
          >
            Burnrate
          </span>
        </div>

        <div className="flex shrink-0 items-center gap-1 opacity-70 transition-opacity group-hover:opacity-100">
          <button
            type="button"
            onClick={() => setGhostMode((v) => !v)}
            aria-label={ghostMode ? "Disable ambient auto-dim" : "Enable ambient auto-dim"}
            title={
              ghostMode
                ? "Auto-dim when safe: ON (click to keep full brightness)"
                : "Auto-dim when safe: OFF (click to enable ghost mode)"
            }
            className="glass-btn flex h-6 w-6 items-center justify-center rounded-full"
            style={{
              borderColor: ghostMode ? "var(--accent-blue)" : "var(--border)",
              color: ghostMode ? "var(--accent-blue-ink)" : "var(--ink-muted)",
              backgroundColor: ghostMode ? "var(--accent-blue-tint)" : "var(--bg-elevated)",
            }}
          >
            {ghostMode ? <EyeOff size={10} /> : <Eye size={10} />}
          </button>

          <button
            type="button"
            onClick={onToggleTheme}
            aria-label="Toggle light or dark glass"
            title="Toggle light / dark glass"
            className="glass-btn flex h-6 w-6 items-center justify-center rounded-full"
            style={{ color: "var(--ink-secondary)" }}
          >
            {theme === "light" ? <Moon size={10} /> : <Sun size={10} />}
          </button>

          <button
            type="button"
            onClick={onExpand}
            aria-label="Expand full Burnrate HUD"
            title="Expand full view"
            className="glass-btn flex h-6 w-6 items-center justify-center rounded-full"
            style={{ color: "var(--ink)" }}
          >
            <Maximize2 size={10} />
          </button>
        </div>
      </div>

      {/* Luxe Distance-Readable Provider Stack (click any card to focus its app) */}
      <div className="qb-scroll flex flex-1 flex-col gap-2">
        {groups.length > 0 ? (
          groups.map((g) => {
            const brand = getProviderBrand(g.provider);
            const fh = g.fiveHour;
            const wk = g.weekly;

            const fhSecs = fh ? computeLiveSecondsLeft(fh.resetsAt, nowMs) : null;
            const wkSecs = wk ? computeLiveSecondsLeft(wk.resetsAt, nowMs) : null;

            const fhTimePct = fh ? computeTimeLeftPct(fh, fhSecs) : null;
            const wkTimePct = wk ? computeTimeLeftPct(wk, wkSecs) : null;

            const fhVis = getBarVisual(
              fh,
              brand.safeBarFill,
              brand.safeBarGlow,
              brand.safePctInk,
            );
            const wkVis = getBarVisual(
              wk,
              brand.safeBarFill,
              brand.safeBarGlow,
              brand.safePctInk,
            );

            const isProviderExpiring = g.highestUrgencyTag === "EXPIRING";

            return (
              <button
                key={g.provider}
                type="button"
                onClick={() => onFocusProvider(g.provider)}
                title={`Click to open ${g.providerLabel} · Bar past white needle = burn before reset`}
                className="glass-card group/row relative flex w-full cursor-pointer items-center gap-3 overflow-hidden rounded-2xl border px-3 py-2.5 text-left transition-transform duration-150 hover:-translate-y-[0.5px] active:scale-[0.985]"
                style={{
                  borderColor: isProviderExpiring
                    ? "var(--accent-red)"
                    : brand.headerBorder,
                  backgroundColor: isProviderExpiring
                    ? "var(--accent-red-tint)"
                    : "var(--bg-elevated)",
                }}
              >
                {/* Ambient Brand Glow */}
                <div
                  aria-hidden="true"
                  className="pointer-events-none absolute inset-0"
                  style={{ background: brand.ambientGlow }}
                />

                {/* Glossy Branded Icon Medallion */}
                <div
                  className="relative flex h-9 w-9 shrink-0 items-center justify-center rounded-xl border"
                  style={{
                    background: brand.iconBg,
                    borderColor: brand.iconBorder,
                    boxShadow: brand.iconGlow,
                  }}
                >
                  <ProviderIcon provider={g.provider} size={18} />
                  {isProviderExpiring && (
                    <span
                      aria-hidden="true"
                      className="absolute -top-1 -right-1 h-2.5 w-2.5 rounded-full border-2"
                      style={{
                        backgroundColor: "var(--accent-red)",
                        borderColor: "var(--bg-elevated)",
                        boxShadow: "0 0 8px var(--accent-red)",
                      }}
                    />
                  )}
                </div>

                {/* Distance-Readable 5H + 7D Meters with Integrated Time-Marker Needles */}
                <div className="relative min-w-0 flex-1 space-y-1.5">
                  {/* 5-Hour Primary Row */}
                  {fh && (
                    <div className="space-y-1">
                      <div className="flex items-baseline justify-between gap-2">
                        <div className="flex items-baseline gap-1.5">
                          <span
                            className="font-mono-tabular text-[19px] font-bold leading-none tracking-[-0.03em]"
                            style={{
                              color: fh.isStandby ? "var(--ink-muted)" : fhVis.ink,
                            }}
                          >
                            {Math.round(fh.remainingPercent)}%
                          </span>
                          <span
                            className="font-mono-tabular rounded-full px-1.5 py-0.5 text-[8px] font-bold tracking-[0.05em]"
                            style={{
                              backgroundColor: fhVis.isExpiring
                                ? "var(--accent-red)"
                                : brand.headerBg,
                              color: fhVis.isExpiring ? "#ffffff" : brand.accentInk,
                            }}
                          >
                            5H
                          </span>
                        </div>

                        <div className="flex items-center gap-1">
                          <span
                            className="font-mono-tabular text-[12px] font-semibold leading-none"
                            style={{
                              color: fh.isStandby
                                ? "var(--ink-muted)"
                                : fhVis.isExpiring
                                  ? "var(--accent-red-ink)"
                                  : "var(--ink)",
                            }}
                          >
                            {fh.isStandby ? "IDLE" : formatCompactCountdown(fhSecs)}
                          </span>
                          <ArrowUpRight
                            size={11}
                            className="opacity-0 transition-opacity duration-150 group-hover/row:opacity-75"
                            style={{ color: "var(--ink-secondary)" }}
                          />
                        </div>
                      </div>

                      {/* 5H Quota Bar + Time-Left Needle */}
                      <div
                        className="relative h-[7px] w-full rounded-full"
                        style={{ backgroundColor: "var(--bg-inset)" }}
                        title={
                          fhTimePct !== null
                            ? `5H quota left: ${Math.round(fh.remainingPercent)}% · Time left: ${Math.round(fhTimePct)}%`
                            : "5H standby"
                        }
                      >
                        <div className="h-full w-full overflow-hidden rounded-full">
                          <div
                            className="liquid-bar relative h-full rounded-full transition-[width] duration-300"
                            style={{
                              width: `${Math.max(0, Math.min(100, fh.remainingPercent))}%`,
                              background: fh.isStandby ? "var(--border)" : fhVis.fill,
                              boxShadow: fh.isStandby ? "none" : fhVis.glow,
                              opacity: fh.isStandby ? 0.5 : 1,
                            }}
                          />
                        </div>
                        {fhTimePct !== null && (
                          <span
                            aria-hidden="true"
                            className="pointer-events-none absolute -top-[2px] -bottom-[2px] w-[2.5px] -translate-x-1/2 rounded-full transition-[left] duration-500"
                            style={{
                              left: `${Math.max(2, Math.min(98, fhTimePct))}%`,
                              backgroundColor: "#ffffff",
                              boxShadow:
                                "0 0 0 1px rgba(15, 23, 42, 0.45), 0 0 6px rgba(255, 255, 255, 0.85)",
                            }}
                          />
                        )}
                      </div>
                    </div>
                  )}

                  {/* Weekly Secondary Row */}
                  {wk && (
                    <div className="flex items-center gap-2">
                      <span
                        className="font-mono-tabular shrink-0 text-[9px] font-semibold tracking-[0.04em]"
                        style={{ color: "var(--ink-muted)" }}
                      >
                        7D
                      </span>
                      <div
                        className="relative h-[5px] flex-1 rounded-full"
                        style={{ backgroundColor: "var(--bg-inset)" }}
                        title={
                          wkTimePct !== null
                            ? `7D quota left: ${Math.round(wk.remainingPercent)}% · Time left: ${Math.round(wkTimePct)}%`
                            : "7D standby"
                        }
                      >
                        <div className="h-full w-full overflow-hidden rounded-full">
                          <div
                            className="h-full rounded-full transition-[width] duration-300"
                            style={{
                              width: `${Math.max(0, Math.min(100, wk.remainingPercent))}%`,
                              background: wkVis.fill,
                            }}
                          />
                        </div>
                        {wkTimePct !== null && (
                          <span
                            aria-hidden="true"
                            className="pointer-events-none absolute -top-[1.5px] -bottom-[1.5px] w-[2px] -translate-x-1/2 rounded-full transition-[left] duration-500"
                            style={{
                              left: `${Math.max(2, Math.min(98, wkTimePct))}%`,
                              backgroundColor: "#ffffff",
                              boxShadow: "0 0 0 1px rgba(15, 23, 42, 0.42)",
                            }}
                          />
                        )}
                      </div>
                      <span
                        className="font-mono-tabular w-8 shrink-0 text-right text-[11px] font-bold"
                        style={{ color: wkVis.ink }}
                      >
                        {Math.round(wk.remainingPercent)}%
                      </span>
                      <span
                        className="font-mono-tabular w-11 shrink-0 text-right text-[10px]"
                        style={{ color: "var(--ink-muted)" }}
                      >
                        {wk.isStandby ? "IDLE" : formatCompactCountdown(wkSecs)}
                      </span>
                    </div>
                  )}
                </div>
              </button>
            );
          })
        ) : (
          <div
            className="flex flex-1 items-center justify-center font-mono-tabular text-[11px]"
            style={{ color: "var(--ink-muted)" }}
          >
            No active quota windows
          </div>
        )}
      </div>
    </div>
  );
}
