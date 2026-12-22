import { useEffect, useState } from "react";
import { Bell, Check, Copy, Download, RefreshCw, Save, Terminal } from "lucide-react";
import {
  getAgentAccessInfo,
  getCustomModelsJson,
  saveCustomModelsJson,
  sendTestNudge,
} from "../lib/api";
import { formatRelativeAge } from "../lib/format";
import type {
  AgentAccessInfo,
  AppConfig,
  QuotaSnapshot,
  SourceMode,
} from "../lib/types";

interface SettingsSyncViewProps {
  config: AppConfig;
  snapshot: QuotaSnapshot | null;
  nowMs: number;
  onUpdateConfig: (next: AppConfig) => Promise<void>;
  onSnapshotUpdated: (snap: QuotaSnapshot) => void;
}

const SOURCE_OPTIONS: { mode: SourceMode; label: string }[] = [
  { mode: "auto", label: "AUTO" },
  { mode: "codexbar", label: "CODEXBAR" },
  { mode: "custom", label: "LOCAL JSON" },
  { mode: "mock", label: "MOCK" },
];

export function SettingsSyncView({
  config,
  snapshot,
  nowMs,
  onUpdateConfig,
  onSnapshotUpdated,
}: SettingsSyncViewProps) {
  const [jsonText, setJsonText] = useState("");
  const [jsonStatus, setJsonStatus] = useState<string | null>(null);
  const [jsonError, setJsonError] = useState<string | null>(null);
  const [weeklyHoursText, setWeeklyHoursText] = useState(
    config.nudgeConfig.weeklyNotifyHours.join(", "),
  );
  const [testNotice, setTestNotice] = useState<string | null>(null);
  const [agentInfo, setAgentInfo] = useState<AgentAccessInfo | null>(null);
  const [copiedKey, setCopiedKey] = useState<string | null>(null);

  useEffect(() => {
    setWeeklyHoursText(config.nudgeConfig.weeklyNotifyHours.join(", "));
  }, [config.nudgeConfig.weeklyNotifyHours]);

  useEffect(() => {
    void loadJsonFromDisk();
    void getAgentAccessInfo()
      .then(setAgentInfo)
      .catch(() => {});
  }, []);

  async function handleCopyText(key: string, value: string) {
    try {
      await navigator.clipboard.writeText(value);
      setCopiedKey(key);
      window.setTimeout(() => {
        setCopiedKey((prev) => (prev === key ? null : prev));
      }, 1800);
    } catch {
      // Clipboard unavailable in non-secure context
    }
  }

  async function loadJsonFromDisk() {
    try {
      const content = await getCustomModelsJson();
      setJsonText(content);
      setJsonError(null);
    } catch (err) {
      setJsonError(String(err));
    }
  }

  async function handleSaveCustomJson() {
    setJsonError(null);
    setJsonStatus(null);
    try {
      const snap = await saveCustomModelsJson(jsonText);
      onSnapshotUpdated(snap);
      setJsonStatus("Saved to ~/.config/burnrate/models.json");
    } catch (err) {
      setJsonError(String(err));
    }
  }

  function handleExportLiveToEditor() {
    if (!snapshot) return;
    const payload = {
      models: snapshot.windows.map((w) => ({
        id: w.id,
        provider: w.provider,
        windowLabel: w.windowLabel,
        windowMinutes: w.windowMinutes,
        usedPercent: w.usedPercent,
        resetsAt: w.resetsAt,
      })),
    };
    setJsonText(JSON.stringify(payload, null, 2));
    setJsonStatus("Loaded current live windows into editor (click Save to write).");
    setJsonError(null);
  }

  async function handleNudgeChange(patch: Partial<AppConfig["nudgeConfig"]>) {
    await onUpdateConfig({
      ...config,
      nudgeConfig: {
        ...config.nudgeConfig,
        ...patch,
      },
    });
  }

  async function handleWeeklyHoursBlur() {
    const parsed = weeklyHoursText
      .split(",")
      .map((s) => Number.parseInt(s.trim(), 10))
      .filter((n) => Number.isFinite(n) && n > 0 && n <= 168);
    const deduped = Array.from(new Set(parsed)).sort((a, b) => b - a);
    if (deduped.length > 0) {
      await handleNudgeChange({ weeklyNotifyHours: deduped });
    } else {
      setWeeklyHoursText(config.nudgeConfig.weeklyNotifyHours.join(", "));
    }
  }

  async function handleSendTestNudge() {
    setTestNotice(null);
    try {
      await sendTestNudge();
      setTestNotice("Local macOS notification sent.");
    } catch (err) {
      setTestNotice(`Error: ${String(err)}`);
    }
  }

  const src = snapshot?.sourceStatus;

  return (
    <div className="space-y-3 pb-2">
      <div className="flex items-center justify-between">
        <span
          className="font-mono-tabular text-[10px] uppercase tracking-[0.1em]"
          style={{ color: "var(--ink-muted)" }}
        >
          03 / DATA ADAPTER & NUDGES
        </span>
        <span
          className="font-mono-tabular text-[9px] uppercase tracking-[0.08em]"
          style={{ color: "var(--accent-blue-ink)" }}
        >
          100% LOCAL · ZERO NETWORK
        </span>
      </div>

      {/* Source Mode Selector */}
      <section
        className="border p-2.5"
        style={{
          borderColor: "var(--border)",
          backgroundColor: "var(--bg-elevated)",
        }}
      >
        <div className="mb-2 flex items-center justify-between">
          <span
            className="font-mono-tabular text-[10px] uppercase tracking-[0.08em]"
            style={{ color: "var(--ink-secondary)" }}
          >
            INPUT SOURCE MODE
          </span>
          <span
            className="font-mono-tabular text-[10px] uppercase"
            style={{ color: "var(--ink-muted)" }}
          >
            ACTIVE: {src?.activeSource ?? "—"}
          </span>
        </div>

        <div
          className="grid grid-cols-4 border"
          style={{ borderColor: "var(--border)" }}
        >
          {SOURCE_OPTIONS.map((opt, idx) => {
            const active = config.sourceMode === opt.mode;
            return (
              <button
                key={opt.mode}
                type="button"
                onClick={() =>
                  onUpdateConfig({ ...config, sourceMode: opt.mode })
                }
                className="font-mono-tabular py-1.5 text-[10px] font-medium tracking-[0.06em]"
                style={{
                  borderRight:
                    idx < SOURCE_OPTIONS.length - 1
                      ? "1px solid var(--border)"
                      : "none",
                  backgroundColor: active
                    ? "var(--accent-blue)"
                    : "transparent",
                  color: active ? "#f4f2ec" : "var(--ink-secondary)",
                }}
              >
                {opt.label}
              </button>
            );
          })}
        </div>

        {/* CodexBar Watcher Status */}
        <div
          className="mt-2.5 border-t pt-2 font-mono-tabular text-[10px]"
          style={{ borderColor: "var(--border)" }}
        >
          <div className="flex items-center justify-between">
            <span style={{ color: "var(--ink-muted)" }}>CODEXBAR WATCHER</span>
            <span
              style={{
                color: src?.codexbarDetected
                  ? "var(--accent-blue-ink)"
                  : "var(--accent-red-ink)",
              }}
            >
              {src?.codexbarDetected ? "READ-ONLY LIVE" : "NOT DETECTED"}
            </span>
          </div>
          {src?.codexbarPath && (
            <div
              className="mt-1 truncate text-[9px]"
              style={{ color: "var(--ink-muted)" }}
              title={src.codexbarPath}
            >
              {src.codexbarPath}
            </div>
          )}
          {src?.codexbarGeneratedAt && (
            <div className="mt-0.5 text-[9px]" style={{ color: "var(--ink-muted)" }}>
              Last CodexBar snapshot: {formatRelativeAge(src.codexbarGeneratedAt, nowMs)}
            </div>
          )}
        </div>
      </section>

      {/* Smart Reset Nudges */}
      <section
        className="border p-2.5"
        style={{
          borderColor: "var(--border)",
          backgroundColor: "var(--bg-elevated)",
        }}
      >
        <div className="mb-2 flex items-center justify-between">
          <span
            className="font-mono-tabular text-[10px] uppercase tracking-[0.08em]"
            style={{ color: "var(--ink-secondary)" }}
          >
            SMART RESET NUDGES
          </span>
          <div className="flex items-center gap-1.5">
            <button
              type="button"
              onClick={handleSendTestNudge}
              className="font-mono-tabular flex items-center gap-1 border px-1.5 py-0.5 text-[9px] uppercase"
              style={{
                borderColor: "var(--border)",
                color: "var(--ink-secondary)",
              }}
            >
              <Bell size={10} />
              <span>TEST</span>
            </button>
            <button
              type="button"
              onClick={() =>
                handleNudgeChange({
                  notificationsEnabled: !config.nudgeConfig.notificationsEnabled,
                })
              }
              className="font-mono-tabular border px-2 py-0.5 text-[9px] font-semibold uppercase"
              style={{
                borderColor: config.nudgeConfig.notificationsEnabled
                  ? "var(--accent-blue)"
                  : "var(--border)",
                backgroundColor: config.nudgeConfig.notificationsEnabled
                  ? "var(--accent-blue-tint)"
                  : "transparent",
                color: config.nudgeConfig.notificationsEnabled
                  ? "var(--accent-blue-ink)"
                  : "var(--ink-muted)",
              }}
            >
              {config.nudgeConfig.notificationsEnabled ? "ON" : "MUTED"}
            </button>
          </div>
        </div>

        {testNotice && (
          <div
            className="font-mono-tabular mb-2 text-[10px]"
            style={{ color: "var(--accent-blue-ink)" }}
          >
            {testNotice}
          </div>
        )}

        <div className="grid grid-cols-2 gap-2">
          <label className="block">
            <span
              className="font-mono-tabular block text-[9px] uppercase"
              style={{ color: "var(--ink-muted)" }}
            >
              5H LEAD TIME (MIN)
            </span>
            <input
              type="number"
              min={5}
              max={240}
              value={config.nudgeConfig.fiveHourNotifyMinutes}
              onChange={(e) => {
                const v = Number.parseInt(e.target.value, 10);
                if (Number.isFinite(v) && v >= 5 && v <= 240) {
                  void handleNudgeChange({ fiveHourNotifyMinutes: v });
                }
              }}
              className="font-mono-tabular mt-1 w-full border px-2 py-1 text-[11px]"
              style={{
                borderColor: "var(--border)",
                backgroundColor: "var(--bg)",
                color: "var(--ink)",
              }}
            />
          </label>

          <label className="block">
            <span
              className="font-mono-tabular block text-[9px] uppercase"
              style={{ color: "var(--ink-muted)" }}
            >
              5H MIN REMAINING (%)
            </span>
            <input
              type="number"
              min={5}
              max={95}
              value={config.nudgeConfig.fiveHourMinRemainingPct}
              onChange={(e) => {
                const v = Number.parseFloat(e.target.value);
                if (Number.isFinite(v) && v >= 5 && v <= 95) {
                  void handleNudgeChange({ fiveHourMinRemainingPct: v });
                }
              }}
              className="font-mono-tabular mt-1 w-full border px-2 py-1 text-[11px]"
              style={{
                borderColor: "var(--border)",
                backgroundColor: "var(--bg)",
                color: "var(--ink)",
              }}
            />
          </label>

          <label className="block">
            <span
              className="font-mono-tabular block text-[9px] uppercase"
              style={{ color: "var(--ink-muted)" }}
            >
              WEEKLY TIERS (HRS)
            </span>
            <input
              type="text"
              value={weeklyHoursText}
              onChange={(e) => setWeeklyHoursText(e.target.value)}
              onBlur={() => void handleWeeklyHoursBlur()}
              placeholder="24, 4"
              className="font-mono-tabular mt-1 w-full border px-2 py-1 text-[11px]"
              style={{
                borderColor: "var(--border)",
                backgroundColor: "var(--bg)",
                color: "var(--ink)",
              }}
            />
          </label>

          <label className="block">
            <span
              className="font-mono-tabular block text-[9px] uppercase"
              style={{ color: "var(--ink-muted)" }}
            >
              WEEKLY MIN LEFT (%)
            </span>
            <input
              type="number"
              min={5}
              max={95}
              value={config.nudgeConfig.weeklyMinRemainingPct}
              onChange={(e) => {
                const v = Number.parseFloat(e.target.value);
                if (Number.isFinite(v) && v >= 5 && v <= 95) {
                  void handleNudgeChange({ weeklyMinRemainingPct: v });
                }
              }}
              className="font-mono-tabular mt-1 w-full border px-2 py-1 text-[11px]"
              style={{
                borderColor: "var(--border)",
                backgroundColor: "var(--bg)",
                color: "var(--ink)",
              }}
            />
          </label>
        </div>
      </section>

      {/* Manual Sync / Local models.json Panel */}
      <section
        className="border p-2.5"
        style={{
          borderColor: "var(--border)",
          backgroundColor: "var(--bg-elevated)",
        }}
      >
        <div className="mb-1.5 flex items-center justify-between gap-2">
          <span
            className="font-mono-tabular text-[10px] uppercase tracking-[0.08em]"
            style={{ color: "var(--ink-secondary)" }}
          >
            MANUAL SYNC · MODELS.JSON
          </span>
          <div className="flex items-center gap-1">
            <button
              type="button"
              onClick={handleExportLiveToEditor}
              className="font-mono-tabular flex items-center gap-1 border px-1.5 py-0.5 text-[9px] uppercase"
              style={{
                borderColor: "var(--border)",
                color: "var(--ink-secondary)",
              }}
              title="Copy current snapshot into custom JSON editor"
            >
              <Download size={10} />
              <span>IMPORT LIVE</span>
            </button>
            <button
              type="button"
              onClick={() => void loadJsonFromDisk()}
              className="font-mono-tabular flex items-center gap-1 border px-1.5 py-0.5 text-[9px] uppercase"
              style={{
                borderColor: "var(--border)",
                color: "var(--ink-secondary)",
              }}
              title="Reload from ~/.config/burnrate/models.json"
            >
              <RefreshCw size={10} />
              <span>RELOAD</span>
            </button>
          </div>
        </div>

        <p
          className="font-mono-tabular mb-1.5 truncate text-[9px]"
          style={{ color: "var(--ink-muted)" }}
        >
          {src?.customModelsPath ?? "~/.config/burnrate/models.json"}
        </p>

        <textarea
          value={jsonText}
          onChange={(e) => setJsonText(e.target.value)}
          rows={7}
          spellCheck={false}
          className="font-mono-tabular w-full resize-y border p-2 text-[10px] leading-relaxed"
          style={{
            borderColor: "var(--border)",
            backgroundColor: "var(--bg)",
            color: "var(--ink)",
          }}
        />

        {jsonError && (
          <div
            className="font-mono-tabular mt-1.5 text-[10px]"
            style={{ color: "var(--accent-red-ink)" }}
          >
            {jsonError}
          </div>
        )}
        {jsonStatus && (
          <div
            className="font-mono-tabular mt-1.5 flex items-center gap-1 text-[10px]"
            style={{ color: "var(--accent-blue-ink)" }}
          >
            <Check size={11} />
            <span>{jsonStatus}</span>
          </div>
        )}

        <div className="mt-2 flex items-center justify-end gap-1.5">
          <button
            type="button"
            onClick={() => void handleSaveCustomJson()}
            className="font-mono-tabular flex items-center gap-1.5 border px-2.5 py-1 text-[10px] font-medium uppercase tracking-[0.06em]"
            style={{
              borderColor: "var(--accent-blue)",
              backgroundColor: "var(--accent-blue)",
              color: "#f4f2ec",
            }}
          >
            <Save size={11} />
            <span>SAVE & SYNC</span>
          </button>
        </div>
      </section>

      {/* Agent Access (MCP / CLI / Live JSON) */}
      <section
        className="border p-2.5"
        style={{
          borderColor: "var(--border)",
          backgroundColor: "var(--bg-elevated)",
        }}
      >
        <div className="mb-1.5 flex items-center justify-between gap-2">
          <span
            className="font-mono-tabular flex items-center gap-1.5 text-[10px] uppercase tracking-[0.08em]"
            style={{ color: "var(--ink-secondary)" }}
          >
            <Terminal size={11} />
            <span>AGENT ACCESS · MCP / CLI / JSON</span>
          </span>
          <span
            className="font-mono-tabular text-[9px] uppercase"
            style={{ color: "var(--accent-blue-ink)" }}
          >
            SCHEMA V1
          </span>
        </div>

        <p
          className="mb-2 text-[10px] leading-snug"
          style={{ color: "var(--ink-muted)" }}
        >
          Point any AI agent at Burnrate via MCP stdio, CLI, or live local JSON to ask how much
          time is left on each subscription and what to prioritize before usage expires.
        </p>

        <div
          className="space-y-1.5 border-t pt-2 font-mono-tabular text-[9px]"
          style={{ borderColor: "var(--border)" }}
        >
          <div className="flex items-center justify-between gap-2">
            <span className="truncate" style={{ color: "var(--ink-muted)" }}>
              SNAPSHOT: {agentInfo?.snapshotJsonPath ?? "~/.config/burnrate/snapshot.json"}
            </span>
            <button
              type="button"
              onClick={() =>
                void handleCopyText(
                  "snapshot",
                  agentInfo?.snapshotJsonPath ?? "~/.config/burnrate/snapshot.json",
                )
              }
              className="flex shrink-0 items-center gap-1 border px-1.5 py-0.5 text-[9px] uppercase"
              style={{ borderColor: "var(--border)", color: "var(--ink-secondary)" }}
            >
              {copiedKey === "snapshot" ? <Check size={9} /> : <Copy size={9} />}
              <span>{copiedKey === "snapshot" ? "COPIED" : "PATH"}</span>
            </button>
          </div>

          <div className="flex items-center justify-between gap-2">
            <span className="truncate" style={{ color: "var(--ink-muted)" }}>
              CLI: {agentInfo?.cliPath ?? "burnrate"} advise --json
            </span>
            <button
              type="button"
              onClick={() =>
                void handleCopyText(
                  "cli",
                  `${agentInfo?.cliPath ?? "burnrate"} advise --json`,
                )
              }
              className="flex shrink-0 items-center gap-1 border px-1.5 py-0.5 text-[9px] uppercase"
              style={{ borderColor: "var(--border)", color: "var(--ink-secondary)" }}
            >
              {copiedKey === "cli" ? <Check size={9} /> : <Copy size={9} />}
              <span>{copiedKey === "cli" ? "COPIED" : "CLI"}</span>
            </button>
          </div>

          <div className="flex items-center justify-between gap-2 pt-1">
            <span style={{ color: "var(--ink-secondary)" }}>MCP SERVER CONFIG (STDIO)</span>
            <button
              type="button"
              onClick={() =>
                void handleCopyText(
                  "mcp",
                  agentInfo?.mcpConfigJson ??
                    '{\n  "mcpServers": {\n    "burnrate": {\n      "command": "burnrate",\n      "args": ["mcp"]\n    }\n  }\n}',
                )
              }
              className="flex shrink-0 items-center gap-1 border px-2 py-0.5 text-[9px] font-medium uppercase"
              style={{
                borderColor: "var(--accent-blue)",
                backgroundColor: "var(--accent-blue-tint)",
                color: "var(--accent-blue-ink)",
              }}
            >
              {copiedKey === "mcp" ? <Check size={9} /> : <Copy size={9} />}
              <span>{copiedKey === "mcp" ? "COPIED MCP JSON" : "COPY MCP JSON"}</span>
            </button>
          </div>
        </div>
      </section>
    </div>
  );
}
