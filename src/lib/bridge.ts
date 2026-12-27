import type { AccountVault } from "./accounts";
import type { ConversationTokenUsage, ProviderSnapshot, TokenUsageSummary, WidgetPreferences } from "../types";
import { DEFAULT_PALETTE_COLORS } from "./quotaTheme";

export interface StartupBootstrap {
  preferences: WidgetPreferences;
  codexSnapshots: ProviderSnapshot[];
  antigravitySnapshot: ProviderSnapshot | null;
  conversationTokenUsage: ConversationTokenUsage;
  accountVault: AccountVault | null;
}

const defaultPreferences: WidgetPreferences = { locked: false, alwaysOnTop: true, pinnedProvider: null, autoRotateSeconds: 12, language: "zh-CN", paletteColors: [...DEFAULT_PALETTE_COLORS] };

export interface PaletteSessionPayload {
  percent: number;
  colors: string[];
}

export type RefreshRequestMode = "auto" | "manual" | "account-relogin";

export function normalizeRefreshRequestMode(value: unknown): RefreshRequestMode {
  return value === "manual" || value === "account-relogin" ? value : "auto";
}

const mockSnapshot: ProviderSnapshot = {
  provider: "codex",
  displayName: "CODEX",
  plan: "PRO",
  shortWindow: { remainingPercent: 74, resetsAt: new Date(Date.now() + 78 * 60_000).toISOString(), windowSeconds: 18_000 },
  weeklyWindow: { remainingPercent: 42, resetsAt: new Date(Date.now() + 3.2 * 86_400_000).toISOString(), windowSeconds: 604_800 },
  resetCredits: 1,
  resetCreditExpiresAt: [new Date(Date.now() + 9 * 86_400_000).toISOString()],
  updatedAt: new Date().toISOString(),
  status: "ok",
  message: null,
};

const mockAntigravitySnapshot: ProviderSnapshot = {
  provider: "antigravity",
  displayName: "ANTIGRAVITY",
  plan: "AI",
  shortWindow: { remainingPercent: 100, resetsAt: new Date(Date.now() + 298 * 60_000).toISOString(), windowSeconds: 18_000 },
  weeklyWindow: { remainingPercent: 74, resetsAt: new Date(Date.now() + 1.8 * 86_400_000).toISOString(), windowSeconds: 604_800 },
  resetCredits: null,
  resetCreditExpiresAt: [],
  modelPools: [
    {
      id: "gemini-models",
      name: "Gemini Models",
      shortWindow: { remainingPercent: 100, resetsAt: new Date(Date.now() + 298 * 60_000).toISOString(), windowSeconds: 18_000 },
      weeklyWindow: { remainingPercent: 74, resetsAt: new Date(Date.now() + 1.8 * 86_400_000).toISOString(), windowSeconds: 604_800 },
    },
    {
      id: "claude-and-gpt-models",
      name: "Claude and GPT models",
      shortWindow: { remainingPercent: 75, resetsAt: new Date(Date.now() + 263 * 60_000).toISOString(), windowSeconds: 18_000 },
      weeklyWindow: { remainingPercent: 87, resetsAt: new Date(Date.now() + 6.9 * 86_400_000).toISOString(), windowSeconds: 604_800 },
    },
  ],
  updatedAt: new Date().toISOString(),
  status: "ok",
  message: null,
};

const mockTokenUsage: TokenUsageSummary = {
  inputTokens: 12_328_760,
  cachedInputTokens: 8_102_400,
  outputTokens: 129_560,
  reasoningOutputTokens: 34_280,
  totalTokens: 12_458_320,
  sessionCount: 92,
  updatedAt: new Date().toISOString(),
};

export const isTauri = () => "__TAURI_INTERNALS__" in window;

let coreApiPromise: Promise<typeof import("@tauri-apps/api/core")> | null = null;
let windowApiPromise: Promise<typeof import("@tauri-apps/api/window")> | null = null;
let lastSyncedWidgetCssScale: number | null = null;
let widgetExpandGeneration = 0;
const EXPAND_VIEWPORT_READY_TIMEOUT_MS = 180;

function waitForExpandedViewport(generation: number): Promise<void> {
  if (typeof window === "undefined") return Promise.resolve();
  const isExpandedViewport = () => window.innerWidth > 120 && window.innerHeight > 120;

  return new Promise<void>((resolve) => {
    let finished = false;
    let frameId: number | null = null;
    let settleFrameId: number | null = null;
    let timeoutId: number | null = null;

    const cleanup = () => {
      if (finished) return;
      finished = true;
      window.removeEventListener("resize", check);
      window.visualViewport?.removeEventListener("resize", check);
      if (frameId !== null) window.cancelAnimationFrame(frameId);
      if (settleFrameId !== null) window.cancelAnimationFrame(settleFrameId);
      if (timeoutId !== null) window.clearTimeout(timeoutId);
      resolve();
    };

    const scheduleSettleFrame = () => {
      if (settleFrameId !== null || finished) return;
      settleFrameId = window.requestAnimationFrame(() => {
        settleFrameId = null;
        cleanup();
      });
    };

    const check = () => {
      if (finished) return;
      if (generation !== widgetExpandGeneration) {
        cleanup();
        return;
      }
      if (isExpandedViewport()) {
        scheduleSettleFrame();
        return;
      }
      if (frameId === null) {
        frameId = window.requestAnimationFrame(() => {
          frameId = null;
          check();
        });
      }
    };

    window.addEventListener("resize", check);
    window.visualViewport?.addEventListener("resize", check);
    timeoutId = window.setTimeout(cleanup, EXPAND_VIEWPORT_READY_TIMEOUT_MS);
    check();
  });
}

function getCoreApi() {
  if (!coreApiPromise) {
    coreApiPromise = import("@tauri-apps/api/core");
  }
  return coreApiPromise;
}

function getWindowApi() {
  if (!windowApiPromise) {
    windowApiPromise = import("@tauri-apps/api/window");
  }
  return windowApiPromise;
}

let startupBootstrapPromise: Promise<StartupBootstrap | null> | null = null;

async function loadStartupBootstrap(): Promise<StartupBootstrap | null> {
  try {
    const { invoke } = await getCoreApi();
    return await invoke<StartupBootstrap>("get_startup_bootstrap");
  } catch {
    return null;
  }
}

if (typeof window !== "undefined" && isTauri()) {
  void getCoreApi();
  void getWindowApi();
  startupBootstrapPromise = loadStartupBootstrap();
}

export async function fetchStartupBootstrap(): Promise<StartupBootstrap | null> {
  if (!isTauri()) return null;
  if (startupBootstrapPromise) {
    const pending = startupBootstrapPromise;
    startupBootstrapPromise = null;
    return pending;
  }
  return loadStartupBootstrap();
}

export async function fetchSnapshots(force = false): Promise<ProviderSnapshot[]> {
  if (!isTauri()) return [mockSnapshot];
  const { invoke } = await getCoreApi();
  return invoke<ProviderSnapshot[]>(force ? "refresh_snapshots" : "get_snapshots");
}

export async function fetchCachedSnapshots(): Promise<ProviderSnapshot[]> {
  if (!isTauri()) return [];
  const { invoke } = await getCoreApi();
  return invoke<ProviderSnapshot[]>("get_cached_snapshots");
}

export async function fetchAntigravitySnapshot(force = false): Promise<ProviderSnapshot> {
  if (!isTauri()) return mockAntigravitySnapshot;
  const { invoke } = await getCoreApi();
  return invoke<ProviderSnapshot>("get_antigravity_snapshot", { force });
}

export async function fetchCachedAntigravitySnapshot(): Promise<ProviderSnapshot | null> {
  if (!isTauri()) return null;
  const { invoke } = await getCoreApi();
  return invoke<ProviderSnapshot | null>("get_cached_antigravity_snapshot");
}

export async function fetchTokenUsage(): Promise<TokenUsageSummary> {
  if (!isTauri()) return mockTokenUsage;
  const { invoke } = await getCoreApi();
  return invoke<TokenUsageSummary>("get_token_usage");
}

export async function fetchConversationTokenUsage(): Promise<ConversationTokenUsage> {
  if (!isTauri()) return { conversationId: null, totalTokens: null };
  const { invoke } = await getCoreApi();
  return invoke<ConversationTokenUsage>("get_conversation_token_usage");
}

export async function getPreferences(): Promise<WidgetPreferences> {
  if (!isTauri()) return defaultPreferences;
  const { invoke } = await getCoreApi();
  return invoke<WidgetPreferences>("get_preferences");
}

export async function updatePreferences(value: WidgetPreferences): Promise<void> {
  if (!isTauri()) return;
  const { invoke } = await getCoreApi();
  await invoke("set_preferences", { preferences: value });
}

export async function setClickThrough(locked: boolean): Promise<WidgetPreferences> {
  if (!isTauri()) return { ...defaultPreferences, locked };
  const { invoke } = await getCoreApi();
  return invoke<WidgetPreferences>("set_widget_locked", { locked });
}

export async function setAlwaysOnTop(alwaysOnTop: boolean): Promise<WidgetPreferences> {
  if (!isTauri()) return { ...defaultPreferences, alwaysOnTop };
  const { invoke } = await getCoreApi();
  return invoke<WidgetPreferences>("set_widget_always_on_top", { alwaysOnTop });
}

export async function startDragging(): Promise<void> {
  if (!isTauri()) return;
  const { getCurrentWindow } = await getWindowApi();
  await getCurrentWindow().startDragging();
}

export async function setWidgetExpanded(expanded: boolean): Promise<void> {
  if (!isTauri()) return;
  const generation = ++widgetExpandGeneration;
  const { getCurrentWindow, LogicalSize } = await getWindowApi();
  const size = expanded ? new LogicalSize(320, 320) : new LogicalSize(100, 100);
  await getCurrentWindow().setSize(size);
  if (expanded) {
    await waitForExpandedViewport(generation);
  }
}

export const ACCOUNT_SWITCHER_COMPACT_HEIGHT = 190;
export const ACCOUNT_SWITCHER_EXPANDED_HEIGHT = 240;
export const ACCOUNT_SWITCHER_NOTICE_EXTRA_HEIGHT = 24;
const ACCOUNT_SWITCHER_RESIZE_MS = 240;
let accountSwitcherResizeGeneration = 0;

export async function setAccountSwitcherExpanded(expanded: boolean, reducedMotion = false, noticeVisible = false): Promise<void> {
  if (!isTauri()) return;
  const generation = ++accountSwitcherResizeGeneration;
  const { getCurrentWindow, LogicalSize } = await import("@tauri-apps/api/window");
  const appWindow = getCurrentWindow();
  const [physicalSize, scaleFactor] = await Promise.all([appWindow.innerSize(), appWindow.scaleFactor()]);
  const startHeight = physicalSize.height / scaleFactor;
  const baseHeight = expanded ? ACCOUNT_SWITCHER_EXPANDED_HEIGHT : ACCOUNT_SWITCHER_COMPACT_HEIGHT;
  const targetHeight = baseHeight + (noticeVisible ? ACCOUNT_SWITCHER_NOTICE_EXTRA_HEIGHT : 0);

  if (reducedMotion || Math.abs(startHeight - targetHeight) < 1) {
    await appWindow.setSize(new LogicalSize(320, targetHeight));
    return;
  }

  const startedAt = performance.now();
  while (generation === accountSwitcherResizeGeneration) {
    const progress = Math.min(1, (performance.now() - startedAt) / ACCOUNT_SWITCHER_RESIZE_MS);
    const eased = 1 - Math.pow(1 - progress, 3);
    const height = startHeight + (targetHeight - startHeight) * eased;
    await appWindow.setSize(new LogicalSize(320, height));
    if (progress >= 1) return;
    await new Promise<void>((resolve) => window.requestAnimationFrame(() => resolve()));
  }
}

export async function setWidgetClip(expanded: boolean): Promise<void> {
  if (!isTauri()) return;
  const { invoke } = await getCoreApi();
  await invoke("set_widget_clip", { expanded });
}

export async function setWidgetClipProgress(progress: number): Promise<void> {
  if (!isTauri()) return;
  const { invoke } = await getCoreApi();
  await invoke("set_widget_clip_progress", { progress: Math.max(0, Math.min(1, progress)) });
}

export function isPlausibleWidgetCssScale(scale: number, nativeScale: number): boolean {
  if (!Number.isFinite(scale) || scale <= 0) return false;
  if (!Number.isFinite(nativeScale) || nativeScale <= 0) return true;
  return scale >= nativeScale * 0.5 && scale <= nativeScale * 1.5;
}

export async function syncWidgetCssScale(cssViewportWidth: number): Promise<void> {
  if (!isTauri() || !Number.isFinite(cssViewportWidth) || cssViewportWidth <= 0) return;
  const [{ invoke }, { getCurrentWindow }] = await Promise.all([
    getCoreApi(),
    getWindowApi(),
  ]);
  // `outerSize()` includes the invisible Win32 frame around a transparent
  // window. The WebView viewport occupies the client area, so using the outer
  // width overestimates the CSS-to-physical scale and lets the native blur
  // surface protrude beyond the card's antialiased corners.
  const [physicalSize, nativeScale] = await Promise.all([
    getCurrentWindow().innerSize(),
    getCurrentWindow().scaleFactor(),
  ]);
  if (Math.abs(window.innerWidth - cssViewportWidth) > 1) return;
  const scale = physicalSize.width / cssViewportWidth;
  if (!isPlausibleWidgetCssScale(scale, nativeScale)) return;
  if (lastSyncedWidgetCssScale !== null && Math.abs(scale - lastSyncedWidgetCssScale) < 0.001) {
    return;
  }
  lastSyncedWidgetCssScale = scale;
  try {
    await invoke("set_widget_css_scale", { scale });
  } catch (error) {
    lastSyncedWidgetCssScale = null;
    throw error;
  }
}

export async function openPalettePreview(percent: number): Promise<void> {
  if (!isTauri()) return;
  const { invoke } = await getCoreApi();
  await invoke("open_palette_preview", { percent });
}

export async function updatePalettePreview(percent: number): Promise<void> {
  if (!isTauri()) return;
  const { invoke } = await getCoreApi();
  await invoke("update_palette_preview", { percent });
}

export async function updatePaletteColors(colors: readonly string[]): Promise<void> {
  if (!isTauri()) return;
  const { invoke } = await getCoreApi();
  await invoke("update_palette_colors", { colors: [...colors] });
}

export async function savePaletteColors(colors: readonly string[]): Promise<WidgetPreferences> {
  if (!isTauri()) return { ...defaultPreferences, paletteColors: [...colors] };
  const { invoke } = await getCoreApi();
  return invoke<WidgetPreferences>("save_palette_colors", { colors: [...colors] });
}

export async function closePalettePreview(): Promise<void> {
  if (!isTauri()) return;
  const { invoke } = await getCoreApi();
  await invoke("close_palette_preview");
}

export async function listenPalettePreview(handlers: {
  onChanged: (percent: number) => void;
  onColorsChanged: (colors: string[]) => void;
  onClosed: () => void;
}): Promise<() => void> {
  if (!isTauri()) return () => undefined;
  const { listen } = await import("@tauri-apps/api/event");
  const [unlistenChanged, unlistenColors, unlistenClosed] = await Promise.all([
    listen<number>("palette-preview-changed", (event) => handlers.onChanged(event.payload)),
    listen<string[]>("palette-colors-changed", (event) => handlers.onColorsChanged(event.payload)),
    listen("palette-preview-closed", handlers.onClosed),
  ]);
  return () => { unlistenChanged(); unlistenColors(); unlistenClosed(); };
}

export async function listenPaletteController(handlers: {
  onOpened: (payload: PaletteSessionPayload) => void;
  onClosing: () => void;
  onColorsChanged: (colors: string[]) => void;
  onPercentChanged?: (percent: number) => void;
}): Promise<() => void> {
  if (!isTauri()) return () => undefined;
  const { listen } = await import("@tauri-apps/api/event");
  const [unlistenOpened, unlistenClosing, unlistenColors, unlistenPercent] = await Promise.all([
    listen<PaletteSessionPayload>("palette-preview-opened", (event) => handlers.onOpened(event.payload)),
    listen("palette-preview-closing", handlers.onClosing),
    listen<string[]>("palette-colors-changed", (event) => handlers.onColorsChanged(event.payload)),
    listen<number>("palette-preview-changed", (event) => handlers.onPercentChanged?.(event.payload)),
  ]);
  return () => { unlistenOpened(); unlistenClosing(); unlistenColors(); unlistenPercent(); };
}

export async function listenDesktopEvents(handlers: {
  onPreferences: (value: WidgetPreferences) => void;
  onRefresh: (mode: RefreshRequestMode) => void;
  onFocusLost: () => void;
  onConversationTokenUsage: (value: ConversationTokenUsage) => void;
  onAntigravitySnapshot?: (value: ProviderSnapshot) => void;
  onAntigravityAccountChanged?: () => void;
  onSnapshotsUpdated?: (values: ProviderSnapshot[]) => void;
}): Promise<() => void> {
  if (!isTauri()) return () => undefined;
  const { listen } = await import("@tauri-apps/api/event");
  const [
    unlistenPreferences,
    unlistenRefresh,
    unlistenFocusLost,
    unlistenConversationTokenUsage,
    unlistenAntigravity,
    unlistenAntigravityAccount,
    unlistenSnapshots,
  ] = await Promise.all([
    listen<WidgetPreferences>("preferences-changed", (event) => handlers.onPreferences(event.payload)),
    listen<RefreshRequestMode>("refresh-requested", (event) => {
      handlers.onRefresh(normalizeRefreshRequestMode(event.payload));
    }),
    listen("widget-focus-lost", handlers.onFocusLost),
    listen<ConversationTokenUsage>("conversation-token-usage", (event) => handlers.onConversationTokenUsage(event.payload)),
    listen<ProviderSnapshot>("antigravity-snapshot-updated", (event) => handlers.onAntigravitySnapshot?.(event.payload)),
    listen("antigravity-account-changed", () => handlers.onAntigravityAccountChanged?.()),
    listen<ProviderSnapshot[]>("snapshots-updated", (event) => handlers.onSnapshotsUpdated?.(event.payload)),
  ]);
  return () => {
    unlistenPreferences();
    unlistenRefresh();
    unlistenFocusLost();
    unlistenConversationTokenUsage();
    unlistenAntigravity();
    unlistenAntigravityAccount();
    unlistenSnapshots();
  };
}
