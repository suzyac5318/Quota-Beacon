export type ProviderId = "codex" | "antigravity";
export type SnapshotStatus = "ok" | "stale" | "loading" | "unavailable" | "signed_out";
export type Language = "zh-CN" | "en";

export interface UsageWindow {
  remainingPercent: number;
  resetsAt: string | null;
  windowSeconds: number;
}

export interface ModelPoolQuota {
  id: string;
  name: string;
  shortWindow: UsageWindow | null;
  weeklyWindow: UsageWindow | null;
}

export interface ProviderSnapshot {
  provider: ProviderId;
  displayName: string;
  plan: string | null;
  shortWindow: UsageWindow | null;
  weeklyWindow: UsageWindow | null;
  resetCredits: number | null;
  resetCreditExpiresAt?: string[];
  modelPools?: ModelPoolQuota[];
  updatedAt: string;
  status: SnapshotStatus;
  message: string | null;
}

export interface TokenUsageSummary {
  inputTokens: number;
  cachedInputTokens: number;
  outputTokens: number;
  reasoningOutputTokens: number;
  totalTokens: number;
  sessionCount: number;
  updatedAt: string;
}

export interface ConversationTokenUsage {
  conversationId: string | null;
  totalTokens: number | null;
}

export type TokenUsageStatus = "loading" | "ready" | "unavailable";

export interface WidgetPreferences {
  locked: boolean;
  alwaysOnTop: boolean;
  pinnedProvider: ProviderId | null;
  autoRotateSeconds: number;
  language: Language;
  paletteColors: string[];
}
