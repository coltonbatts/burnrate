import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  AgentAccessInfo,
  AppConfig,
  CycleHistoryEntry,
  HudMode,
  QuotaSnapshot,
} from "./types";

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export async function fetchSnapshot(): Promise<QuotaSnapshot> {
  return invoke<QuotaSnapshot>("get_snapshot");
}

export async function refreshSnapshot(): Promise<QuotaSnapshot> {
  return invoke<QuotaSnapshot>("refresh_now");
}

export async function fetchConfig(): Promise<AppConfig> {
  return invoke<AppConfig>("get_config");
}

export async function saveConfig(config: AppConfig): Promise<AppConfig> {
  return invoke<AppConfig>("save_config", { config });
}

export async function fetchHistory(): Promise<CycleHistoryEntry[]> {
  return invoke<CycleHistoryEntry[]>("get_history");
}

export async function clearHistory(): Promise<CycleHistoryEntry[]> {
  return invoke<CycleHistoryEntry[]>("clear_history");
}

export async function snoozeWindow(
  windowId: string,
  minutes = 60,
): Promise<QuotaSnapshot> {
  return invoke<QuotaSnapshot>("snooze_window", { windowId, minutes });
}

export async function dismissWindowCycle(
  windowId: string,
  resetsAtIso: string,
): Promise<QuotaSnapshot> {
  return invoke<QuotaSnapshot>("dismiss_window_cycle", { windowId, resetsAtIso });
}

export async function resetWindowNudge(windowId: string): Promise<QuotaSnapshot> {
  return invoke<QuotaSnapshot>("reset_window_nudge", { windowId });
}

export async function getCustomModelsJson(): Promise<string> {
  return invoke<string>("get_custom_models_json");
}

export async function saveCustomModelsJson(rawJson: string): Promise<QuotaSnapshot> {
  return invoke<QuotaSnapshot>("save_custom_models_json", { rawJson });
}

export async function setHudMode(mode: HudMode): Promise<HudMode> {
  return invoke<HudMode>("set_hud_mode", { mode });
}

export async function setAlwaysOnTop(alwaysOnTop: boolean): Promise<boolean> {
  return invoke<boolean>("set_always_on_top", { alwaysOnTop });
}

export async function sendTestNudge(): Promise<void> {
  return invoke<void>("send_test_nudge");
}

export async function focusProviderApp(provider: string): Promise<string> {
  return invoke<string>("focus_provider_app", { provider });
}

export async function getAgentAccessInfo(): Promise<AgentAccessInfo> {
  return invoke<AgentAccessInfo>("get_agent_access_info");
}

export async function listenSnapshots(
  handler: (snapshot: QuotaSnapshot) => void,
): Promise<UnlistenFn> {
  return listen<QuotaSnapshot>("burnrate://snapshot", (event) => {
    handler(event.payload);
  });
}

export async function listenHudMode(
  handler: (mode: HudMode) => void,
): Promise<UnlistenFn> {
  return listen<HudMode>("burnrate://hud-mode", (event) => {
    handler(event.payload);
  });
}
