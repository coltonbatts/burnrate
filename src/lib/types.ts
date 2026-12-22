export type WindowKind = "five_hour" | "weekly";

export type UrgencyTag = "SAFE" | "USE_IT" | "EXPIRING";

export type SourceMode = "auto" | "codexbar" | "custom" | "mock";

export type ThemeMode = "light" | "dark";

export type HudMode = "expanded" | "slim";

export interface QuotaWindow {
  id: string;
  provider: string;
  providerLabel: string;
  windowLabel: string;
  windowKind: WindowKind;
  windowMinutes: number;
  usedPercent: number;
  remainingPercent: number;
  resetsAt: string | null;
  resetDescription: string | null;
  updatedAt: string | null;
  sourceKind: string;
  secondsUntilReset: number | null;
  requiredBurnPctPerHour: number | null;
  urgencyScore: number;
  urgencyTag: UrgencyTag;
  isStandby: boolean;
  snoozedUntil: string | null;
  dismissedForCycle: boolean;
}

export interface CreditBalance {
  provider: string;
  providerLabel: string;
  balanceText: string;
  updatedAt: string | null;
}

export interface SourceStatus {
  activeSource: string;
  sourceMode: SourceMode;
  codexbarDetected: boolean;
  codexbarPath: string | null;
  codexbarGeneratedAt: string | null;
  customModelsPath: string;
  customModelsExists: boolean;
  warning: string | null;
}

export type PaceStatus =
  | "standby"
  | "done"
  | "coasting"
  | "on_pace"
  | "push"
  | "over_capacity";

export interface PacerConfig {
  activeStartHour: number;
  activeEndHour: number;
  includeWeekends: boolean;
  monthlyPlanCostUsd: Record<string, number>;
}

export interface WindowPaceMetrics {
  windowId: string;
  windowKind: WindowKind;
  windowLabel: string;
  remainingPercent: number;
  activeHoursLeft: number;
  wallHoursLeft: number;
  usedWallClockFallback: boolean;
  targetPctPerActiveHour: number;
  targetPctPerDay: number;
  observedPctPerActiveHour: number | null;
  effectivePctPerActiveHour: number;
  isCalibrated: boolean;
  calibrationSamples: number;
  estimatedWorkHoursLeft: number;
  paceMultiplier: number;
  paceStatus: PaceStatus;
  isStandby: boolean;
}

export interface ProviderPacePlan {
  provider: string;
  providerLabel: string;
  isBigThree: boolean;
  bigThreeGroup: string | null;
  drivingWindowId: string | null;
  drivingWindowKind: WindowKind | null;
  fiveHour: WindowPaceMetrics | null;
  weekly: WindowPaceMetrics | null;
  targetPctPerActiveHour: number;
  targetPctPerDay: number;
  headlineAdvice: string;
  recommendedMinutesPerHour: number;
  loadFraction: number;
  paceStatus: PaceStatus;
  fiveHourToWeeklyRatio: number | null;
  ratioIsCalibrated: boolean;
  sessionsNeededForWeekly: number | null;
  usableSessionsRemaining: number | null;
  fiveHourFillPctPerSession: number | null;
  sessionBottleneck: boolean;
  startSessionNow: boolean;
  monthlyPlanCostUsd: number | null;
  atRiskUsdThisCycle: number | null;
}

export interface PacerSummary {
  activeHoursPerDay: number;
  activeScheduleLabel: string;
  isCurrentlyActiveHour: boolean;
  heroHeadline: string;
  heroSubtext: string;
  totalLoadFraction: number;
  totalMinutesPerHour: number;
  parallelThreadsNeeded: number;
  calibratedProviderCount: number;
  providers: ProviderPacePlan[];
}

export interface QuotaSnapshot {
  windows: QuotaWindow[];
  credits: CreditBalance[];
  mostUrgent: QuotaWindow | null;
  trayTitle: string;
  sourceStatus: SourceStatus;
  pacer: PacerSummary;
  capturedAt: string;
}

export interface CycleHistoryEntry {
  id: string;
  provider: string;
  providerLabel: string;
  windowLabel: string;
  windowKind: WindowKind;
  resetsAt: string;
  burnedPercent: number;
  expiredUnusedPercent: number;
  source: string;
  recordedAt: string;
}

export interface NudgeConfig {
  notificationsEnabled: boolean;
  fiveHourNotifyMinutes: number;
  fiveHourMinRemainingPct: number;
  weeklyNotifyHours: number[];
  weeklyMinRemainingPct: number;
}

export interface AppConfig {
  theme: ThemeMode;
  alwaysOnTop: boolean;
  hudMode: HudMode;
  sourceMode: SourceMode;
  nudgeConfig: NudgeConfig;
  pacerConfig: PacerConfig;
}

export interface AgentAccessInfo {
  snapshotJsonPath: string;
  statusMarkdownPath: string;
  cliPath: string;
  mcpConfigJson: string;
}
