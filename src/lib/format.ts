import type { PaceStatus, QuotaWindow, UrgencyTag, WindowKind } from "./types";

export function computeLiveSecondsLeft(resetsAt: string | null, nowMs: number): number | null {
  if (!resetsAt) return null;
  const targetMs = Date.parse(resetsAt);
  if (Number.isNaN(targetMs)) return null;
  return Math.max(0, Math.floor((targetMs - nowMs) / 1000));
}

export function formatLiveCountdown(seconds: number | null): string {
  if (seconds === null) return "STANDBY";
  if (seconds <= 0) return "RESETTING";

  const days = Math.floor(seconds / 86400);
  const hours = Math.floor((seconds % 86400) / 3600);
  const mins = Math.floor((seconds % 3600) / 60);
  const secs = seconds % 60;

  const pad = (n: number) => String(n).padStart(2, "0");

  if (days > 0) {
    return `${days}d ${pad(hours)}h ${pad(mins)}m`;
  }
  if (hours > 0) {
    return `${hours}h ${pad(mins)}m ${pad(secs)}s`;
  }
  return `${pad(mins)}m ${pad(secs)}s`;
}

export function formatCompactCountdown(seconds: number | null): string {
  if (seconds === null) return "IDLE";
  if (seconds <= 0) return "0m";
  const totalMins = Math.ceil(seconds / 60);
  const days = Math.floor(totalMins / 1440);
  const hours = Math.floor((totalMins % 1440) / 60);
  const mins = totalMins % 60;

  if (days > 0) return `${days}d ${hours}h`;
  if (hours > 0) return mins > 0 ? `${hours}h ${mins}m` : `${hours}h`;
  return `${mins}m`;
}

export function formatResetClock(resetsAt: string | null): string {
  if (!resetsAt) return "Starts on next request";
  const date = new Date(resetsAt);
  if (Number.isNaN(date.getTime())) return "Unknown";

  const now = new Date();
  const sameDay =
    date.getFullYear() === now.getFullYear() &&
    date.getMonth() === now.getMonth() &&
    date.getDate() === now.getDate();

  if (sameDay) {
    return date.toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });
  }
  return date.toLocaleString([], {
    month: "short",
    day: "numeric",
    hour: "numeric",
    minute: "2-digit",
  });
}

export function formatRelativeAge(iso: string | null, nowMs: number): string {
  if (!iso) return "never";
  const ms = Date.parse(iso);
  if (Number.isNaN(ms)) return "unknown";
  const diffSec = Math.max(0, Math.floor((nowMs - ms) / 1000));
  if (diffSec < 10) return "just now";
  if (diffSec < 60) return `${diffSec}s ago`;
  const mins = Math.floor(diffSec / 60);
  if (mins < 60) return `${mins}m ago`;
  const hrs = Math.floor(mins / 60);
  return `${hrs}h ago`;
}

export function formatHistoryDate(iso: string): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return "—";
  return date.toLocaleString([], {
    month: "short",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    hour12: false,
  });
}

export function shortProviderCode(provider: string): string {
  switch (provider.toLowerCase()) {
    case "antigravity":
      return "AGY";
    case "openrouter":
      return "OR";
    default:
      return provider.toUpperCase();
  }
}

export function windowKindBadge(kind: WindowKind): string {
  return kind === "five_hour" ? "5H" : "7D";
}

export function urgencyTagLabel(tag: UrgencyTag): string {
  switch (tag) {
    case "EXPIRING":
      return "EXPIRING";
    case "USE_IT":
      return "USE IT";
    case "SAFE":
      return "SAFE";
  }
}

export function formatRequiredBurn(window: QuotaWindow, liveSeconds: number | null): string {
  if (window.isStandby || liveSeconds === null) {
    return "Standby · resets after first call";
  }
  if (liveSeconds <= 0) {
    return "Cycle resetting now";
  }
  if (window.remainingPercent <= 0.5) {
    return "Quota fully utilized";
  }
  const hoursLeft = Math.max(liveSeconds / 3600, 1 / 60);
  const rate = window.remainingPercent / hoursLeft;
  if (rate >= 100) {
    return `Need >100%/hr to clear ${Math.round(window.remainingPercent)}%`;
  }
  return `Pace ${rate.toFixed(1)}%/hr to burn ${Math.round(window.remainingPercent)}%`;
}

export function paceStatusLabel(status: PaceStatus): string {
  switch (status) {
    case "standby":
      return "READY";
    case "done":
      return "ALL USED";
    case "coasting":
      return "ON TRACK";
    case "on_pace":
      return "ON TRACK";
    case "push":
      return "USE MORE";
    case "over_capacity":
      return "USE NOW";
  }
}

export function formatHourLabel(hour24: number): string {
  const h = Math.max(0, Math.min(24, Math.round(hour24)));
  if (h === 0 || h === 24) return "12 AM";
  if (h === 12) return "12 PM";
  return h < 12 ? `${h} AM` : `${h - 12} PM`;
}

export function formatActiveHours(hours: number): string {
  if (hours <= 0.05) return "0m";
  if (hours < 1) return `${Math.round(hours * 60)}m`;
  if (hours < 10) return `${hours.toFixed(1)}h`;
  return `${Math.round(hours)}h`;
}
