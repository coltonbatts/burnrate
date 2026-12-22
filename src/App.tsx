import { useCallback, useEffect, useMemo, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  ChevronUp,
  Minus,
  Moon,
  Pin,
  PinOff,
  RefreshCw,
  Sun,
} from "lucide-react";
import { HistoryView } from "./components/HistoryView";
import { PacerView } from "./components/PacerView";
import {
  ProviderQuotaCard,
  type ProviderGroup,
} from "./components/ProviderQuotaCard";
import { SettingsSyncView } from "./components/SettingsSyncView";
import { SlimHudBar } from "./components/SlimHudBar";
import {
  clearHistory,
  dismissWindowCycle,
  fetchConfig,
  fetchHistory,
  fetchSnapshot,
  focusProviderApp,
  isTauriRuntime,
  listenHudMode,
  listenSnapshots,
  refreshSnapshot,
  resetWindowNudge,
  saveConfig,
  setAlwaysOnTop,
  setHudMode,
  snoozeWindow,
} from "./lib/api";
import { formatRelativeAge } from "./lib/format";
import type {
  AppConfig,
  CycleHistoryEntry,
  HudMode,
  QuotaSnapshot,
  QuotaWindow,
  ThemeMode,
  UrgencyTag,
  WindowPaceMetrics,
} from "./lib/types";

const URGENCY_RANK: Record<UrgencyTag, number> = {
  EXPIRING: 3,
  USE_IT: 2,
  SAFE: 1,
};

function groupWindowsByProvider(windows: QuotaWindow[]): ProviderGroup[] {
  const byProvider = new Map<string, ProviderGroup>();

  for (const w of windows) {
    let group = byProvider.get(w.provider);
    if (!group) {
      group = {
        provider: w.provider,
        providerLabel: w.providerLabel,
        fiveHour: null,
        weekly: null,
        extras: [],
        highestUrgencyScore: w.urgencyScore,
        highestUrgencyTag: w.urgencyTag,
        soonestResetSecs: w.secondsUntilReset,
        freshestUpdatedAt: w.updatedAt,
      };
      byProvider.set(w.provider, group);
    }

    if (w.windowKind === "five_hour" && !group.fiveHour) {
      group.fiveHour = w;
    } else if (w.windowKind === "weekly" && !group.weekly) {
      group.weekly = w;
    } else {
      group.extras.push(w);
    }

    if (w.urgencyScore > group.highestUrgencyScore) {
      group.highestUrgencyScore = w.urgencyScore;
    }
    if (URGENCY_RANK[w.urgencyTag] > URGENCY_RANK[group.highestUrgencyTag]) {
      group.highestUrgencyTag = w.urgencyTag;
    }
    if (w.secondsUntilReset !== null) {
      if (
        group.soonestResetSecs === null ||
        w.secondsUntilReset < group.soonestResetSecs
      ) {
        group.soonestResetSecs = w.secondsUntilReset;
      }
    }
    if (w.updatedAt) {
      if (
        !group.freshestUpdatedAt ||
        Date.parse(w.updatedAt) > Date.parse(group.freshestUpdatedAt)
      ) {
        group.freshestUpdatedAt = w.updatedAt;
      }
    }
  }

  return Array.from(byProvider.values()).sort((a, b) => {
    if (b.highestUrgencyScore !== a.highestUrgencyScore) {
      return b.highestUrgencyScore - a.highestUrgencyScore;
    }
    if (a.soonestResetSecs !== null && b.soonestResetSecs !== null) {
      return a.soonestResetSecs - b.soonestResetSecs;
    }
    if (a.soonestResetSecs !== null) return -1;
    if (b.soonestResetSecs !== null) return 1;
    return a.providerLabel.localeCompare(b.providerLabel);
  });
}

type ActiveTab = "quotas" | "pacer" | "history" | "adapter";

const DEFAULT_CONFIG: AppConfig = {
  theme: "light",
  alwaysOnTop: true,
  hudMode: "expanded",
  sourceMode: "auto",
  nudgeConfig: {
    notificationsEnabled: true,
    fiveHourNotifyMinutes: 60,
    fiveHourMinRemainingPct: 40,
    weeklyNotifyHours: [24, 4],
    weeklyMinRemainingPct: 25,
  },
  pacerConfig: {
    activeStartHour: 9,
    activeEndHour: 18,
    includeWeekends: true,
    monthlyPlanCostUsd: {},
  },
};

export function App() {
  const [config, setConfig] = useState<AppConfig>(DEFAULT_CONFIG);
  const [snapshot, setSnapshot] = useState<QuotaSnapshot | null>(null);
  const [history, setHistory] = useState<CycleHistoryEntry[]>([]);
  const [activeTab, setActiveTab] = useState<ActiveTab>("quotas");
  const [nowMs, setNowMs] = useState<number>(() => Date.now());
  const [refreshing, setRefreshing] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  // Apply light/dark surface tokens to root element
  useEffect(() => {
    document.documentElement.setAttribute("data-theme", config.theme);
  }, [config.theme]);

  // Live 1-second timer for jitter-free tabular countdowns
  useEffect(() => {
    const id = window.setInterval(() => {
      setNowMs(Date.now());
    }, 1000);
    return () => window.clearInterval(id);
  }, []);

  // Initial load + Tauri backend event subscriptions
  useEffect(() => {
    let active = true;
    const unlisteners: (() => void)[] = [];

    async function bootstrap() {
      if (!isTauriRuntime()) {
        setErrorMsg("Run inside Tauri (`npm run tauri dev`) for local CodexBar watching.");
        return;
      }
      try {
        const [cfg, snap, hist] = await Promise.all([
          fetchConfig(),
          fetchSnapshot(),
          fetchHistory(),
        ]);
        if (!active) return;
        setConfig(cfg);
        setSnapshot(snap);
        setHistory(hist);

        const unSnap = await listenSnapshots((nextSnap) => {
          setSnapshot(nextSnap);
          void fetchHistory().then((h) => setHistory(h));
        });
        const unMode = await listenHudMode((mode) => {
          setConfig((prev) => ({ ...prev, hudMode: mode }));
        });
        unlisteners.push(unSnap, unMode);
      } catch (err) {
        if (active) setErrorMsg(String(err));
      }
    }

    void bootstrap();
    return () => {
      active = false;
      for (const un of unlisteners) un();
    };
  }, []);

  const handleUpdateConfig = useCallback(async (next: AppConfig) => {
    setConfig(next);
    if (!isTauriRuntime()) return;
    try {
      const saved = await saveConfig(next);
      setConfig(saved);
    } catch (err) {
      setErrorMsg(String(err));
    }
  }, []);

  const handleToggleTheme = useCallback(() => {
    const nextTheme: ThemeMode = config.theme === "light" ? "dark" : "light";
    void handleUpdateConfig({ ...config, theme: nextTheme });
  }, [config, handleUpdateConfig]);

  const handleTogglePin = useCallback(async () => {
    const next = !config.alwaysOnTop;
    setConfig((prev) => ({ ...prev, alwaysOnTop: next }));
    if (!isTauriRuntime()) return;
    try {
      await setAlwaysOnTop(next);
    } catch (err) {
      setErrorMsg(String(err));
    }
  }, [config.alwaysOnTop]);

  const handleHudMode = useCallback(async (mode: HudMode) => {
    setConfig((prev) => ({ ...prev, hudMode: mode }));
    if (!isTauriRuntime()) return;
    try {
      await setHudMode(mode);
    } catch (err) {
      setErrorMsg(String(err));
    }
  }, []);

  const handleRefresh = useCallback(async () => {
    if (!isTauriRuntime()) return;
    setRefreshing(true);
    try {
      const [snap, hist] = await Promise.all([refreshSnapshot(), fetchHistory()]);
      setSnapshot(snap);
      setHistory(hist);
      setErrorMsg(null);
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setRefreshing(false);
    }
  }, []);

  const handleHideToTray = useCallback(async () => {
    if (!isTauriRuntime()) return;
    await getCurrentWindow().hide();
  }, []);

  const handleSnooze = useCallback(async (windowId: string) => {
    if (!isTauriRuntime()) return;
    const snap = await snoozeWindow(windowId, 60);
    setSnapshot(snap);
  }, []);

  const handleDismissCycle = useCallback(async (windowId: string, resetsAtIso: string) => {
    if (!isTauriRuntime()) return;
    const snap = await dismissWindowCycle(windowId, resetsAtIso);
    setSnapshot(snap);
  }, []);

  const handleResetNudge = useCallback(async (windowId: string) => {
    if (!isTauriRuntime()) return;
    const snap = await resetWindowNudge(windowId);
    setSnapshot(snap);
  }, []);

  const handleClearHistory = useCallback(async () => {
    if (!isTauriRuntime()) return;
    const cleared = await clearHistory();
    setHistory(cleared);
  }, []);

  const handleFocusProvider = useCallback(async (provider: string) => {
    if (!isTauriRuntime()) return;
    try {
      await focusProviderApp(provider);
    } catch {
      // Quietly ignore if provider has no installed macOS app
    }
  }, []);

  const providerGroups = useMemo(
    () => groupWindowsByProvider(snapshot?.windows ?? []),
    [snapshot],
  );

  const expiringCount = useMemo(
    () => (snapshot?.windows ?? []).filter((w) => w.urgencyTag === "EXPIRING").length,
    [snapshot],
  );

  const useItCount = useMemo(
    () => (snapshot?.windows ?? []).filter((w) => w.urgencyTag === "USE_IT").length,
    [snapshot],
  );

  const paceByWindowId = useMemo(() => {
    const map = new Map<string, WindowPaceMetrics>();
    for (const p of snapshot?.pacer?.providers ?? []) {
      if (p.fiveHour) map.set(p.fiveHour.windowId, p.fiveHour);
      if (p.weekly) map.set(p.weekly.windowId, p.weekly);
    }
    return map;
  }, [snapshot]);

  // Luxe Compact Mode (always persistently floats on top across all Spaces)
  if (config.hudMode === "slim") {
    return (
      <SlimHudBar
        groups={providerGroups}
        nowMs={nowMs}
        theme={config.theme}
        onExpand={() => void handleHudMode("expanded")}
        onToggleTheme={handleToggleTheme}
        onFocusProvider={(provider) => void handleFocusProvider(provider)}
      />
    );
  }

  return (
    <div className="glass-shell flex h-full w-full flex-col overflow-hidden rounded-[24px]">
      {/* Top Drag Header */}
      <header className="flex shrink-0 items-center justify-between px-4 pt-3.5 pb-2.5">
        <div
          data-tauri-drag-region
          className="flex min-w-0 flex-1 cursor-grab items-center gap-2 active:cursor-grabbing"
        >
          <span className="font-editorial text-[14px] font-bold tracking-[-0.02em]">
            Burnrate
          </span>
          <span
            className="font-mono-tabular rounded-full border px-2 py-0.5 text-[9px] font-medium uppercase tracking-[0.06em]"
            style={{
              borderColor:
                snapshot?.sourceStatus.activeSource === "mock"
                  ? "var(--accent-red)"
                  : "var(--border)",
              backgroundColor: "var(--bg-inset)",
              color:
                snapshot?.sourceStatus.activeSource === "mock"
                  ? "var(--accent-red-ink)"
                  : "var(--ink-secondary)",
            }}
          >
            {snapshot?.sourceStatus.activeSource ?? "syncing"}
          </span>
        </div>

        <div className="ml-2 flex shrink-0 items-center gap-1.5">
          <button
            type="button"
            onClick={() => void handleRefresh()}
            aria-label="Refresh local snapshot"
            title="Refresh local snapshot"
            className="glass-btn flex h-7 w-7 items-center justify-center rounded-full"
            style={{ color: "var(--ink-secondary)" }}
          >
            <RefreshCw size={12} className={refreshing ? "animate-spin" : ""} />
          </button>

          <button
            type="button"
            onClick={() => void handleTogglePin()}
            aria-label={config.alwaysOnTop ? "Unpin always on top" : "Pin always on top"}
            title={config.alwaysOnTop ? "Always on top: ON" : "Always on top: OFF"}
            className="glass-btn flex h-7 w-7 items-center justify-center rounded-full"
            style={{
              borderColor: config.alwaysOnTop ? "var(--accent-blue)" : "var(--border)",
              color: config.alwaysOnTop ? "var(--accent-blue-ink)" : "var(--ink-muted)",
              backgroundColor: config.alwaysOnTop ? "var(--accent-blue-tint)" : "var(--bg-elevated)",
            }}
          >
            {config.alwaysOnTop ? <Pin size={12} /> : <PinOff size={12} />}
          </button>

          <button
            type="button"
            onClick={handleToggleTheme}
            aria-label="Toggle theme"
            title={config.theme === "light" ? "Switch to dark glass" : "Switch to light glass"}
            className="glass-btn flex h-7 w-7 items-center justify-center rounded-full"
            style={{ color: "var(--ink-secondary)" }}
          >
            {config.theme === "light" ? <Moon size={12} /> : <Sun size={12} />}
          </button>

          <button
            type="button"
            onClick={() => void handleHudMode("slim")}
            aria-label="Switch to luxe compact mode"
            title="Switch to luxe compact mode"
            className="glass-btn flex h-7 w-7 items-center justify-center rounded-full"
            style={{ color: "var(--ink-secondary)" }}
          >
            <ChevronUp size={13} />
          </button>

          <button
            type="button"
            onClick={() => void handleHideToTray()}
            aria-label="Hide to menu bar"
            title="Hide HUD to macOS menu bar"
            className="glass-btn flex h-7 w-7 items-center justify-center rounded-full"
            style={{ color: "var(--ink-secondary)" }}
          >
            <Minus size={12} />
          </button>
        </div>
      </header>

      {/* Floating Pill Segmented Navigation */}
      <div className="shrink-0 px-3.5 pb-2">
        <nav
          className="glass-pill grid grid-cols-4 gap-1 rounded-2xl border p-1"
          style={{ borderColor: "var(--border)" }}
          aria-label="Burnrate sections"
        >
          {(
            [
              {
                id: "quotas" as const,
                label: "Quotas",
                badge: expiringCount > 0 ? `${expiringCount}!` : `${providerGroups.length}`,
                alert: expiringCount > 0,
              },
              {
                id: "pacer" as const,
                label: "Pacer",
                badge: (snapshot?.pacer?.providers ?? []).some(
                  (p) =>
                    p.weekly &&
                    !p.weekly.isStandby &&
                    (p.sessionBottleneck ||
                      (p.fiveHourFillPctPerSession !== null &&
                        p.fiveHourFillPctPerSession >= 85)),
                )
                  ? "5H!"
                  : `${snapshot?.pacer?.providers.length ?? 0}`,
                alert: (snapshot?.pacer?.providers ?? []).some(
                  (p) =>
                    p.weekly &&
                    !p.weekly.isStandby &&
                    (p.sessionBottleneck ||
                      (p.fiveHourFillPctPerSession !== null &&
                        p.fiveHourFillPctPerSession >= 85)),
                ),
              },
              {
                id: "history" as const,
                label: "Ledger",
                badge: `${history.length}`,
                alert: false,
              },
              {
                id: "adapter" as const,
                label: "Adapter",
                badge: config.sourceMode.toUpperCase(),
                alert: false,
              },
            ] as const
          ).map((tab) => {
            const isActive = activeTab === tab.id;
            return (
              <button
                key={tab.id}
                type="button"
                onClick={() => setActiveTab(tab.id)}
                className="flex items-center justify-center gap-1 rounded-xl px-1.5 py-1.5 text-[10.5px] font-semibold transition-all"
                style={{
                  backgroundColor: isActive ? "var(--bg-elevated)" : "transparent",
                  color: isActive ? "var(--ink)" : "var(--ink-muted)",
                  boxShadow: isActive ? "var(--glass-card-shadow)" : "none",
                }}
              >
                <span>{tab.label}</span>
                <span
                  className="font-mono-tabular rounded-full px-1 py-0.5 text-[8.5px] font-semibold"
                  style={{
                    backgroundColor: tab.alert
                      ? "var(--accent-red-tint)"
                      : isActive
                        ? "var(--bg-inset)"
                        : "transparent",
                    color: tab.alert
                      ? "var(--accent-red-ink)"
                      : isActive
                        ? "var(--accent-blue-ink)"
                        : "var(--ink-muted)",
                  }}
                >
                  {tab.badge}
                </span>
              </button>
            );
          })}
        </nav>
      </div>

      {/* Scrollable Main Content */}
      <main className="qb-scroll flex-1 px-3.5 pt-1 pb-3">
        {(errorMsg || snapshot?.sourceStatus.warning) && (
          <div
            className="mb-3 rounded-2xl border px-3 py-2 font-mono-tabular text-[10px]"
            style={{
              borderColor: "var(--accent-red)",
              backgroundColor: "var(--accent-red-tint)",
              color: "var(--accent-red-ink)",
            }}
          >
            {errorMsg ?? snapshot?.sourceStatus.warning}
          </div>
        )}

        {activeTab === "quotas" && (
          <div className="space-y-3">
            {/* Summary Spec Strip */}
            <div className="flex items-center justify-between px-1">
              <span
                className="font-mono-tabular text-[10px] font-medium uppercase tracking-[0.08em]"
                style={{ color: "var(--ink-muted)" }}
              >
                5H + 7D · By Provider
              </span>
              <div className="flex items-center gap-2 font-mono-tabular text-[10px] font-semibold">
                {expiringCount > 0 && (
                  <span
                    className="rounded-full px-2 py-0.5"
                    style={{
                      backgroundColor: "var(--accent-red-tint)",
                      color: "var(--accent-red-ink)",
                    }}
                  >
                    {expiringCount} expiring
                  </span>
                )}
                {useItCount > 0 && (
                  <span
                    className="rounded-full px-2 py-0.5"
                    style={{
                      backgroundColor: "var(--accent-amber-tint)",
                      color: "var(--accent-amber-ink)",
                    }}
                  >
                    {useItCount} use it
                  </span>
                )}
              </div>
            </div>

            {providerGroups.length > 0 ? (
              <div className="space-y-3">
                {providerGroups.map((group, idx) => (
                  <ProviderQuotaCard
                    key={group.provider}
                    group={group}
                    rank={idx + 1}
                    nowMs={nowMs}
                    paceByWindowId={paceByWindowId}
                    onSnooze={(id) => void handleSnooze(id)}
                    onDismissCycle={(id, iso) => void handleDismissCycle(id, iso)}
                    onResetNudge={(id) => void handleResetNudge(id)}
                    onFocusProvider={(provider) => void handleFocusProvider(provider)}
                  />
                ))}
              </div>
            ) : (
              <div
                className="glass-card rounded-[20px] border p-5 text-center"
                style={{ borderColor: "var(--border)" }}
              >
                <p className="font-mono-tabular text-[11px] font-semibold" style={{ color: "var(--ink-secondary)" }}>
                  No quota windows loaded
                </p>
                <p className="mt-1 text-[11px]" style={{ color: "var(--ink-muted)" }}>
                  Open the Adapter tab to switch to Mock Mode or import `~/.config/burnrate/models.json`.
                </p>
              </div>
            )}

            {/* Optional Non-Windowed Credit Balances (e.g. OpenRouter) */}
            {snapshot && snapshot.credits.length > 0 && (
              <div
                className="glass-card rounded-2xl border px-3.5 py-2.5"
                style={{ borderColor: "var(--border)" }}
              >
                <div
                  className="font-mono-tabular mb-1 text-[9px] font-semibold uppercase tracking-[0.08em]"
                  style={{ color: "var(--ink-muted)" }}
                >
                  Prepaid Balances
                </div>
                <div className="flex flex-wrap gap-3">
                  {snapshot.credits.map((c) => (
                    <div key={c.provider} className="font-mono-tabular text-[11px]">
                      <span style={{ color: "var(--ink-secondary)" }}>{c.providerLabel}: </span>
                      <span className="font-semibold">{c.balanceText}</span>
                    </div>
                  ))}
                </div>
              </div>
            )}
          </div>
        )}

        {activeTab === "pacer" && (
          <PacerView
            pacer={snapshot?.pacer ?? null}
            config={config}
            onUpdateConfig={(next) => void handleUpdateConfig(next)}
            onFocusProvider={(provider) => void handleFocusProvider(provider)}
          />
        )}

        {activeTab === "history" && (
          <HistoryView
            entries={history}
            onClearHistory={handleClearHistory}
          />
        )}

        {activeTab === "adapter" && (
          <SettingsSyncView
            config={config}
            snapshot={snapshot}
            nowMs={nowMs}
            onUpdateConfig={handleUpdateConfig}
            onSnapshotUpdated={(snap) => setSnapshot(snap)}
          />
        )}
      </main>

      {/* Bottom Frosted Status Footer */}
      <footer
        className="flex shrink-0 items-center justify-between border-t px-4 py-2 font-mono-tabular text-[9px] uppercase tracking-[0.06em]"
        style={{
          borderColor: "var(--border)",
          backgroundColor: "var(--bg-inset)",
          color: "var(--ink-muted)",
        }}
      >
        <span className="truncate">
          {snapshot?.trayTitle ?? "BURNRATE"}
        </span>
        <span className="ml-2 shrink-0">
          Sync {formatRelativeAge(snapshot?.capturedAt ?? null, nowMs)}
        </span>
      </footer>
    </div>
  );
}

export default App;
