import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { ProviderSwitcher } from "./components/ProviderSwitcher";
import { QuotaCard } from "./components/QuotaCard";
import { closeAccountSwitcher, getAccountVault, listenAccountEvents, openAccountSwitcher, updateAccountSwitcherTheme, type AccountVault, type AccountWindowTheme } from "./lib/accounts";
import { closePalettePreview, fetchAntigravitySnapshot, fetchCachedAntigravitySnapshot, fetchCachedSnapshots, fetchConversationTokenUsage, fetchSnapshots, fetchStartupBootstrap, fetchTokenUsage, getPreferences, listenDesktopEvents, listenPalettePreview, openPalettePreview, setAlwaysOnTop, setWidgetClipProgress, setWidgetExpanded, startDragging, syncWidgetCssScale, updatePreferences } from "./lib/bridge";
import { clampPercent, getPrimaryQuota } from "./lib/format";
import { copy, nextLanguage, normalizeLanguage } from "./lib/i18n";
import { DEFAULT_PALETTE_COLORS, normalizePaletteColors } from "./lib/quotaTheme";
import { nextRefreshSchedule } from "./lib/refreshPolicy";
import { mergeSnapshots } from "./lib/snapshots";
import { createExpandProgressFilter, EXPAND_COMMIT_LAG_FRAMES, measureCardExpandProgress } from "./lib/widgetClipSync";
import type { ConversationTokenUsage, ProviderId, ProviderSnapshot, TokenUsageStatus, TokenUsageSummary, WidgetPreferences } from "./types";

const DEFAULT_PREFS: WidgetPreferences = { locked: false, alwaysOnTop: true, pinnedProvider: null, autoRotateSeconds: 12, language: "zh-CN", paletteColors: [...DEFAULT_PALETTE_COLORS] };
const REFRESH_SCHEDULER_INTERVAL_MS = 1_000;
const ANTIGRAVITY_REFRESH_INTERVAL_MS = 45_000;
const ANTIGRAVITY_TAB_STALE_MS = 15_000;
const ANTIGRAVITY_FAILURE_DELAYS_MS = [5_000, 15_000, 30_000] as const;
const TOKEN_USAGE_REFRESH_INTERVAL_MS = 60_000;
const HOVER_LIFT_MS = 36;
const COLLAPSE_DELAY_MS = 120;
const CLIP_SYNC_EPSILON = 0.002;
const EXPAND_CLIP_TRACK_TIMEOUT_MS = 900;
const COLLAPSE_CLIP_TRACK_TIMEOUT_MS = 380;
type RefreshMode = "auto" | "manual" | "after-switch";

function reportOperationError(message: string, error?: unknown) {
  console.warn(message, error);
}

export default function App() {
  const [snapshots, setSnapshots] = useState<ProviderSnapshot[]>([]);
  const [antigravitySnapshot, setAntigravitySnapshot] = useState<ProviderSnapshot | null>(null);
  const [antigravityLoading, setAntigravityLoading] = useState(false);
  const [selectedProvider, setSelectedProvider] = useState<ProviderId>("codex");
  const [preferences, setPreferences] = useState(DEFAULT_PREFS);
  const [activeIndex, setActiveIndex] = useState(0);
  const [hovered, setHovered] = useState(false);
  const [compact, setCompact] = useState(() => window.innerWidth <= 120 || window.innerHeight <= 120);
  const [consumingProviders, setConsumingProviders] = useState<Set<string>>(() => new Set());
  const [palettePercent, setPalettePercent] = useState<number | null>(null);
  const [paletteDraft, setPaletteDraft] = useState<string[] | null>(null);
  const [tokenUsage, setTokenUsage] = useState<TokenUsageSummary | null>(null);
  const [tokenUsageStatus, setTokenUsageStatus] = useState<TokenUsageStatus>("loading");
  const [conversationTokenUsage, setConversationTokenUsage] = useState<ConversationTokenUsage>({ conversationId: null, totalTokens: null });
  const [accountVault, setAccountVault] = useState<AccountVault | null>(null);
  const accountRevision = useRef(0);
  const antigravityRevision = useRef(0);
  const failures = useRef(0);
  const hasSuccessfulRefresh = useRef(false);
  const nextAutoRefreshAt = useRef(0);
  const refreshInFlight = useRef<Promise<void> | null>(null);
  const nextAntigravityRefreshAt = useRef(0);
  const antigravityFailures = useRef(0);
  const antigravityInFlight = useRef<Promise<void> | null>(null);
  const previousPrimary = useRef(new Map<string, number>());
  const consumptionTimers = useRef(new Map<string, number>());
  const paletteActive = useRef(false);
  const accountActive = useRef(false);
  const accountOpening = useRef(false);
  const accountClosing = useRef(false);
  const paletteOpening = useRef(false);
  const paletteClosing = useRef(false);
  const hoveredRef = useRef(false);
  const compactRef = useRef(compact);
  compactRef.current = compact;
  const clipProgressRef = useRef(compact ? 0 : 1);
  const clipSyncInFlight = useRef(false);
  const pendingClipProgress = useRef<number | null>(null);
  const clipSyncFrame = useRef<number | null>(null);
  const clipSyncGeneration = useRef(0);
  const expandSequence = useRef(0);
  const expandFrame = useRef<number | null>(null);
  const hoverExpandTimer = useRef<number | null>(null);
  const collapseDelayTimer = useRef<number | null>(null);
  const collapseResizeTimer = useRef<number | null>(null);
  const language = normalizeLanguage(preferences.language);
  const t = copy[language];

  const flushWidgetClipProgress = useCallback((value: number) => {
    clipSyncInFlight.current = true;
    void setWidgetClipProgress(value)
      .catch((error) => {
        reportOperationError("Widget clip progress sync failed.", error);
      })
      .finally(() => {
        const queued = pendingClipProgress.current;
        if (queued !== null) {
          pendingClipProgress.current = null;
          flushWidgetClipProgress(queued);
          return;
        }
        clipSyncInFlight.current = false;
      });
  }, []);

  const emitWidgetClipProgress = useCallback((progress: number, force = false) => {
    const clamped = Math.max(0, Math.min(1, progress));
    if (
      force
      || Math.abs(clamped - clipProgressRef.current) >= CLIP_SYNC_EPSILON
      || ((clamped === 0 || clamped === 1) && clipProgressRef.current !== clamped)
    ) {
      clipProgressRef.current = clamped;
      if (clipSyncInFlight.current) {
        pendingClipProgress.current = clamped;
        return;
      }
      flushWidgetClipProgress(clamped);
    }
  }, [flushWidgetClipProgress]);

  const stopWidgetClipSync = useCallback(() => {
    clipSyncGeneration.current += 1;
    if (clipSyncFrame.current !== null) {
      window.cancelAnimationFrame(clipSyncFrame.current);
      clipSyncFrame.current = null;
    }
  }, []);

  const startWidgetClipSync = useCallback((targetExpanded: boolean, onSettled?: () => void) => {
    stopWidgetClipSync();
    const generation = clipSyncGeneration.current;
    const startedAt = performance.now();
    const filter = targetExpanded ? createExpandProgressFilter(EXPAND_COMMIT_LAG_FRAMES) : null;
    let card: HTMLElement | null = null;

    const step = () => {
      if (clipSyncGeneration.current !== generation) return;
      if (!card || !card.isConnected) {
        card = document.querySelector<HTMLElement>("main.quota-card, main.loading-card");
      }
      const rect = card?.getBoundingClientRect();
      const measured = rect
        ? measureCardExpandProgress(rect.width, rect.height, window.innerWidth, window.innerHeight)
        : null;
      const elapsed = performance.now() - startedAt;

      if (targetExpanded) {
        if (measured !== null) {
          if (clipProgressRef.current > measured) {
            emitWidgetClipProgress(measured);
          }
          const filtered = filter!.push(measured);
          if (filtered !== null) {
            emitWidgetClipProgress(filtered, filtered === 1);
          }
          if (filter!.isSettled()) {
            emitWidgetClipProgress(1, true);
            clipSyncFrame.current = null;
            onSettled?.();
            return;
          }
        }
        if (elapsed >= EXPAND_CLIP_TRACK_TIMEOUT_MS) {
          emitWidgetClipProgress(1, true);
          clipSyncFrame.current = null;
          onSettled?.();
          return;
        }
        clipSyncFrame.current = window.requestAnimationFrame(step);
        return;
      }

      if (measured !== null) {
        emitWidgetClipProgress(measured, measured <= CLIP_SYNC_EPSILON);
        if (measured <= CLIP_SYNC_EPSILON) {
          emitWidgetClipProgress(0, true);
          clipSyncFrame.current = null;
          onSettled?.();
          return;
        }
      }
      if (elapsed >= COLLAPSE_CLIP_TRACK_TIMEOUT_MS) {
        emitWidgetClipProgress(0, true);
        clipSyncFrame.current = null;
        onSettled?.();
        return;
      }
      clipSyncFrame.current = window.requestAnimationFrame(step);
    };

    clipSyncFrame.current = window.requestAnimationFrame(step);
  }, [emitWidgetClipProgress, stopWidgetClipSync]);

  const clearWidgetMotionTimers = useCallback(() => {
    expandSequence.current += 1;
    stopWidgetClipSync();
    for (const timer of [hoverExpandTimer, collapseDelayTimer, collapseResizeTimer]) {
      if (timer.current !== null) window.clearTimeout(timer.current);
      timer.current = null;
    }
    if (expandFrame.current !== null) {
      window.cancelAnimationFrame(expandFrame.current);
      expandFrame.current = null;
    }
  }, [stopWidgetClipSync]);

  useEffect(() => {
    emitWidgetClipProgress(compactRef.current ? 0 : 1, true);
  }, [emitWidgetClipProgress]);

  useEffect(() => {
    let frame = 0;
    let timer: number | null = null;
    let lastDpr = window.devicePixelRatio;
    const scheduleScaleSync = () => {
      window.cancelAnimationFrame(frame);
      frame = window.requestAnimationFrame(() => {
        void syncWidgetCssScale(window.innerWidth);
      });
    };
    const syncScale = () => {
      if (window.devicePixelRatio !== lastDpr) {
        lastDpr = window.devicePixelRatio;
        if (timer !== null) {
          window.clearTimeout(timer);
          timer = null;
        }
        scheduleScaleSync();
        return;
      }
      if (timer !== null) window.clearTimeout(timer);
      timer = window.setTimeout(() => {
        timer = null;
        scheduleScaleSync();
      }, 220);
    };
    scheduleScaleSync();
    window.addEventListener("resize", syncScale);
    window.visualViewport?.addEventListener("resize", syncScale);
    return () => {
      window.cancelAnimationFrame(frame);
      if (timer !== null) window.clearTimeout(timer);
      window.removeEventListener("resize", syncScale);
      window.visualViewport?.removeEventListener("resize", syncScale);
    };
  }, []);

  const scheduleCollapse = useCallback((withHoverDelay = true) => {
    if (paletteActive.current || accountActive.current) return;
    if (collapseDelayTimer.current !== null) window.clearTimeout(collapseDelayTimer.current);
    collapseDelayTimer.current = window.setTimeout(() => {
      collapseDelayTimer.current = null;
      if (hoveredRef.current || paletteActive.current || accountActive.current) return;
      compactRef.current = true;
      setCompact(true);
      let resized = false;
      const finishCollapseResize = () => {
        if (resized || hoveredRef.current || paletteActive.current || accountActive.current) return;
        resized = true;
        if (collapseResizeTimer.current !== null) {
          window.clearTimeout(collapseResizeTimer.current);
          collapseResizeTimer.current = null;
        }
        emitWidgetClipProgress(0, true);
        void setWidgetExpanded(false).catch((error) => reportOperationError("Widget collapse failed.", error));
      };
      startWidgetClipSync(false, finishCollapseResize);
      if (collapseResizeTimer.current !== null) window.clearTimeout(collapseResizeTimer.current);
      collapseResizeTimer.current = window.setTimeout(finishCollapseResize, COLLAPSE_CLIP_TRACK_TIMEOUT_MS);
    }, withHoverDelay ? COLLAPSE_DELAY_MS : 0);
  }, [emitWidgetClipProgress, startWidgetClipSync]);

  const applyCodexSnapshots = useCallback((values: ProviderSnapshot[]) => {
    const hasFailure = values.some((item) => item.status !== "ok");
    const schedule = nextRefreshSchedule(failures.current, hasFailure, !hasSuccessfulRefresh.current);
    failures.current = schedule.failures;
    nextAutoRefreshAt.current = Date.now() + schedule.delayMs;
    if (!hasFailure) hasSuccessfulRefresh.current = true;
    for (const item of values) {
      const nextPrimary = getPrimaryQuota(item)?.window.remainingPercent;
      const previous = previousPrimary.current.get(item.provider);
      if (nextPrimary !== undefined && previous !== undefined && nextPrimary < previous) {
        setConsumingProviders((current) => new Set(current).add(item.provider));
        const oldTimer = consumptionTimers.current.get(item.provider);
        if (oldTimer !== undefined) window.clearTimeout(oldTimer);
        const timer = window.setTimeout(() => {
          setConsumingProviders((current) => { const next = new Set(current); next.delete(item.provider); return next; });
          consumptionTimers.current.delete(item.provider);
        }, 5 * 60_000);
        consumptionTimers.current.set(item.provider, timer);
      }
      if (nextPrimary !== undefined) previousPrimary.current.set(item.provider, nextPrimary);
    }
    setSnapshots((current) => mergeSnapshots(current, values));
  }, []);

  const refresh = useCallback((mode: RefreshMode = "auto"): Promise<void> => {
    if (refreshInFlight.current) return refreshInFlight.current;
    if (mode === "auto" && Date.now() < nextAutoRefreshAt.current) return Promise.resolve();

    const revision = accountRevision.current;
    const request = (async () => {
      try {
        const values = await fetchSnapshots(mode !== "after-switch");
        if (revision !== accountRevision.current) return;
        applyCodexSnapshots(values);
      } catch {
        if (revision !== accountRevision.current) return;
        const schedule = nextRefreshSchedule(failures.current, true, !hasSuccessfulRefresh.current);
        failures.current = schedule.failures;
        nextAutoRefreshAt.current = Date.now() + schedule.delayMs;
        setSnapshots((current) => current.length > 0
          ? current.map((item) => ({ ...item, status: "stale", message: "Refresh failed. Please try again later." }))
          : [{ provider: "codex", displayName: "CODEX", plan: null, shortWindow: null, weeklyWindow: null, resetCredits: null, resetCreditExpiresAt: [], updatedAt: new Date().toISOString(), status: "unavailable", message: "Quota is temporarily unavailable. It will retry automatically." }]);
      }
    })();
    refreshInFlight.current = request;
    void request.finally(() => {
      if (refreshInFlight.current === request) refreshInFlight.current = null;
    });
    return request;
  }, [applyCodexSnapshots]);

  const applyAntigravitySnapshot = useCallback((value: ProviderSnapshot) => {
    setAntigravityLoading(false);
    const isFailure = value.status !== "ok";
    if (!isFailure) {
      antigravityFailures.current = 0;
      nextAntigravityRefreshAt.current = Date.now() + ANTIGRAVITY_REFRESH_INTERVAL_MS;
    } else {
      const index = Math.min(antigravityFailures.current, ANTIGRAVITY_FAILURE_DELAYS_MS.length - 1);
      antigravityFailures.current = Math.min(antigravityFailures.current + 1, ANTIGRAVITY_FAILURE_DELAYS_MS.length);
      nextAntigravityRefreshAt.current = Date.now() + ANTIGRAVITY_FAILURE_DELAYS_MS[index];
    }
    const nextPrimary = getPrimaryQuota(value)?.window.remainingPercent;
    const previous = previousPrimary.current.get(value.provider);
    if (nextPrimary !== undefined && previous !== undefined && nextPrimary < previous) {
      setConsumingProviders((current) => new Set(current).add(value.provider));
      const oldTimer = consumptionTimers.current.get(value.provider);
      if (oldTimer !== undefined) window.clearTimeout(oldTimer);
      const timer = window.setTimeout(() => {
        setConsumingProviders((current) => { const next = new Set(current); next.delete(value.provider); return next; });
        consumptionTimers.current.delete(value.provider);
      }, 5 * 60_000);
      consumptionTimers.current.set(value.provider, timer);
    }
    if (nextPrimary !== undefined) previousPrimary.current.set(value.provider, nextPrimary);
    setAntigravitySnapshot((current) => mergeSnapshots(current ? [current] : [], [value])[0] ?? value);
  }, []);

  const refreshAntigravity = useCallback((mode: "auto" | "manual" = "auto"): Promise<void> => {
    if (antigravityInFlight.current) return antigravityInFlight.current;
    if (mode === "auto" && Date.now() < nextAntigravityRefreshAt.current) return Promise.resolve();

    setAntigravityLoading(true);
    const revision = antigravityRevision.current;
    const request = (async () => {
      try {
        const value = await fetchAntigravitySnapshot(mode === "manual");
        if (revision !== antigravityRevision.current) return;
        applyAntigravitySnapshot(value);
      } catch {
        if (revision !== antigravityRevision.current) return;
        const index = Math.min(antigravityFailures.current, ANTIGRAVITY_FAILURE_DELAYS_MS.length - 1);
        antigravityFailures.current = Math.min(antigravityFailures.current + 1, ANTIGRAVITY_FAILURE_DELAYS_MS.length);
        nextAntigravityRefreshAt.current = Date.now() + ANTIGRAVITY_FAILURE_DELAYS_MS[index];
        setAntigravitySnapshot((current) => current && (current.shortWindow || current.weeklyWindow)
          ? { ...current, status: "stale", message: "Refresh failed. Please try again later." }
          : {
              provider: "antigravity",
              displayName: "ANTIGRAVITY",
              plan: null,
              shortWindow: null,
              weeklyWindow: null,
              resetCredits: null,
              resetCreditExpiresAt: [],
              modelPools: [],
              updatedAt: new Date().toISOString(),
              status: "unavailable",
              message: "Antigravity quota is temporarily unavailable. It will retry automatically.",
            });
      } finally {
        if (revision === antigravityRevision.current) {
          setAntigravityLoading(false);
        }
      }
    })();
    antigravityInFlight.current = request;
    void request.finally(() => {
      if (antigravityInFlight.current === request) antigravityInFlight.current = null;
    });
    return request;
  }, [applyAntigravitySnapshot]);

  const tokenScanPending = useRef(false);
  const tokenRetry = useRef<number | null>(null);
  const refreshTokenUsage = useCallback(async () => {
    if (tokenScanPending.current) return;
    tokenScanPending.current = true;
    try {
      const value = await fetchTokenUsage();
      setTokenUsage(value);
      setTokenUsageStatus("ready");
      if (tokenRetry.current !== null) window.clearTimeout(tokenRetry.current);
      tokenRetry.current = null;
    } catch {
      setTokenUsageStatus("unavailable");
      if (tokenRetry.current === null) {
        tokenRetry.current = window.setTimeout(() => {
          tokenRetry.current = null;
          void refreshTokenUsage();
        }, 5_000);
      }
    } finally {
      tokenScanPending.current = false;
    }
  }, []);

  const refreshAfterAccountSwitch = useCallback(async () => {
    const revision = ++accountRevision.current;
    previousPrimary.current.clear();
    failures.current = 0;
    hasSuccessfulRefresh.current = false;
    setSnapshots([]);
    void fetchCachedSnapshots().then((cached) => {
      if (revision === accountRevision.current && cached.length > 0) {
        setSnapshots((current) => current.length > 0 ? mergeSnapshots(cached, current) : cached);
      }
    }).catch(() => undefined);
    const previousRequest = refreshInFlight.current;
    if (previousRequest) {
      await previousRequest.catch(() => undefined);
      if (refreshInFlight.current === previousRequest) refreshInFlight.current = null;
    }
    if (revision !== accountRevision.current) return;
    nextAutoRefreshAt.current = 0;
    // The desktop request may have already retried for the new identity.
    // get_snapshots checks the active account before reusing its recent result.
    await refresh(previousRequest ? "after-switch" : "manual");
  }, [refresh]);

  useEffect(() => {
    let cancelled = false;
    const loadPreferencesFallback = async (cachedAntigravityPromise: Promise<ProviderSnapshot | null>) => {
      let lastError: unknown = null;
      for (let attempt = 0; attempt < 3; attempt += 1) {
        try {
          const value = await getPreferences();
          if (!cancelled) {
            const normalized = { ...DEFAULT_PREFS, ...value, language: normalizeLanguage(value.language), paletteColors: normalizePaletteColors(value.paletteColors) };
            if (normalized.pinnedProvider === "antigravity") {
              const cachedAntigravity = await cachedAntigravityPromise;
              if (cancelled) return;
              setPreferences(normalized);
              if (cachedAntigravity) {
                setAntigravitySnapshot((current) => current ? mergeSnapshots([cachedAntigravity], [current])[0] : cachedAntigravity);
              }
              setSelectedProvider("antigravity");
            } else {
              setPreferences(normalized);
              if (normalized.pinnedProvider === "codex") {
                setSelectedProvider("codex");
              }
            }
          }
          return;
        } catch (error) {
          lastError = error;
          if (attempt < 2) await new Promise((resolve) => window.setTimeout(resolve, 300));
        }
      }
      if (!cancelled) console.warn("Unable to read settings; continuing with defaults.", lastError);
    };

    const hydrateStartup = async () => {
      const bootstrap = await fetchStartupBootstrap().catch(() => null);
      if (cancelled) return;
      if (bootstrap) {
        const normalized = {
          ...DEFAULT_PREFS,
          ...bootstrap.preferences,
          language: normalizeLanguage(bootstrap.preferences.language),
          paletteColors: normalizePaletteColors(bootstrap.preferences.paletteColors),
        };
        setPreferences(normalized);
        if (normalized.pinnedProvider === "antigravity" || normalized.pinnedProvider === "codex") {
          setSelectedProvider(normalized.pinnedProvider);
        }
        if (accountRevision.current === 0 && bootstrap.codexSnapshots.length > 0) {
          setSnapshots((current) => current.length > 0 ? mergeSnapshots(bootstrap.codexSnapshots, current) : bootstrap.codexSnapshots);
        }
        if (bootstrap.antigravitySnapshot) {
          const cachedAgy = bootstrap.antigravitySnapshot;
          setAntigravitySnapshot((current) => current ? mergeSnapshots([cachedAgy], [current])[0] : cachedAgy);
        }
        if (bootstrap.conversationTokenUsage.conversationId !== null || bootstrap.conversationTokenUsage.totalTokens !== null) {
          setConversationTokenUsage(bootstrap.conversationTokenUsage);
        }
        if (bootstrap.accountVault) {
          setAccountVault(bootstrap.accountVault);
        }
        return;
      }

      const cachedAntigravityPromise = fetchCachedAntigravitySnapshot().catch(() => null);
      void fetchCachedSnapshots().then((values) => {
        if (!cancelled && accountRevision.current === 0 && values.length > 0) {
          setSnapshots((current) => current.length > 0 ? mergeSnapshots(values, current) : values);
        }
      }).catch(() => undefined);
      void cachedAntigravityPromise.then((value) => {
        if (!cancelled && value) {
          setAntigravitySnapshot((current) => current ? mergeSnapshots([value], [current])[0] : value);
        }
      });
      void fetchConversationTokenUsage().then((value) => {
        if (!cancelled && (value.conversationId !== null || value.totalTokens !== null)) {
          setConversationTokenUsage(value);
        }
      }).catch(() => undefined);
      void getAccountVault().then(setAccountVault).catch(() => undefined);
      await loadPreferencesFallback(cachedAntigravityPromise);
    };

    void hydrateStartup();
    void refresh("manual");
    void refreshAntigravity("auto");
    return () => { cancelled = true; for (const timer of consumptionTimers.current.values()) window.clearTimeout(timer); consumptionTimers.current.clear(); };
  }, [refresh, refreshAntigravity]);

  useEffect(() => {
    let cancelled = false;
    let cleanup = () => {};
    void listenPalettePreview({
      onChanged: (value) => setPalettePercent(clampPercent(value)),
      onColorsChanged: (colors) => setPaletteDraft(normalizePaletteColors(colors)),
      onClosed: () => {
        paletteActive.current = false;
        paletteOpening.current = false;
        paletteClosing.current = false;
        setPalettePercent(null);
        setPaletteDraft(null);
        if (!hoveredRef.current) scheduleCollapse(false);
      },
    }).then((unlisten) => { if (cancelled) unlisten(); else cleanup = unlisten; });
    return () => { cancelled = true; cleanup(); };
  }, [scheduleCollapse]);

  useEffect(() => {
    let cancelled = false;
    let cleanup = () => {};
    void listenAccountEvents({
      onVault: setAccountVault,
      onSwitched: () => {
        void refreshAfterAccountSwitch();
      },
      onError: (message) => reportOperationError(message),
      onClosed: () => {
        accountActive.current = false;
        accountOpening.current = false;
        accountClosing.current = false;
        if (!hoveredRef.current) scheduleCollapse(false);
      },
    }).then((unlisten) => { if (cancelled) unlisten(); else cleanup = unlisten; });
    return () => { cancelled = true; cleanup(); };
  }, [refreshAfterAccountSwitch, scheduleCollapse]);

  useEffect(() => () => clearWidgetMotionTimers(), [clearWidgetMotionTimers]);

  useEffect(() => {
    const closeFromWidgetInteraction = (event: PointerEvent) => {
      if (!accountActive.current || accountClosing.current) return;
      const target = event.target;
      if (target instanceof Element && target.closest(".account-chip")) return;
      accountClosing.current = true;
      if (accountOpening.current) return;
      void closeAccountSwitcher().catch((error) => {
        accountClosing.current = false;
        reportOperationError("Unable to close account manager.", error);
      });
    };
    document.addEventListener("pointerdown", closeFromWidgetInteraction, true);
    return () => document.removeEventListener("pointerdown", closeFromWidgetInteraction, true);
  }, []);

  useEffect(() => {
    let cancelled = false;
    let cleanup: () => void = () => {};
    void listenDesktopEvents({
      onPreferences: (value) => {
        const normalized = { ...DEFAULT_PREFS, ...value, language: normalizeLanguage(value.language), paletteColors: normalizePaletteColors(value.paletteColors) };
        setPreferences(normalized);
        if (normalized.pinnedProvider === "antigravity" || normalized.pinnedProvider === "codex") {
          setSelectedProvider(normalized.pinnedProvider);
        }
      },
      onRefresh: (mode) => {
        if (mode === "account-relogin") {
          void refreshAfterAccountSwitch();
          return;
        }
        void refresh(mode);
        if (mode === "manual") void refreshAntigravity("manual");
      },
      onFocusLost: () => {
        hoveredRef.current = false;
        setHovered(false);
        if (paletteActive.current) {
          if (paletteClosing.current) return;
          paletteClosing.current = true;
          void closePalettePreview().catch((error) => {
            paletteClosing.current = false;
            reportOperationError("Unable to close color preview.", error);
          });
          return;
        }
        if (accountActive.current) {
          if (accountClosing.current) return;
          accountClosing.current = true;
          void closeAccountSwitcher().catch((error) => {
            accountClosing.current = false;
            reportOperationError("Unable to close account manager.", error);
          });
          return;
        }
        scheduleCollapse(false);
      },
      onConversationTokenUsage: setConversationTokenUsage,
      onAntigravitySnapshot: applyAntigravitySnapshot,
      onAntigravityAccountChanged: () => {
        antigravityRevision.current += 1;
        antigravityFailures.current = 0;
        nextAntigravityRefreshAt.current = 0;
        previousPrimary.current.delete("antigravity");
        setAntigravitySnapshot(null);
        setAntigravityLoading(true);
      },
      onSnapshotsUpdated: (values) => {
        if (values.length > 0) {
          applyCodexSnapshots(values);
        }
      },
    }).then((value) => {
      if (cancelled) value(); else cleanup = value;
    }).catch((error) => reportOperationError("Desktop event listener failed to start.", error));
    return () => { cancelled = true; cleanup(); };
  }, [applyAntigravitySnapshot, applyCodexSnapshots, refresh, refreshAfterAccountSwitch, refreshAntigravity, scheduleCollapse]);

  useEffect(() => {
    const id = window.setInterval(() => {
      void refresh("auto");
      void refreshAntigravity("auto");
    }, REFRESH_SCHEDULER_INTERVAL_MS);
    return () => window.clearInterval(id);
  }, [refresh, refreshAntigravity]);

  useEffect(() => {
    tokenRetry.current = null;
    void refreshTokenUsage();
    const id = window.setInterval(() => void refreshTokenUsage(), TOKEN_USAGE_REFRESH_INTERVAL_MS);
    return () => {
      window.clearInterval(id);
      if (tokenRetry.current !== null) window.clearTimeout(tokenRetry.current);
      tokenRetry.current = -1;
    };
  }, [refreshTokenUsage]);

  useEffect(() => {
    const refreshWhenActive = () => {
      if (document.visibilityState === "visible") {
        void refresh("auto");
        void refreshAntigravity("auto");
      }
    };
    window.addEventListener("focus", refreshWhenActive);
    document.addEventListener("visibilitychange", refreshWhenActive);
    return () => {
      window.removeEventListener("focus", refreshWhenActive);
      document.removeEventListener("visibilitychange", refreshWhenActive);
    };
  }, [refresh, refreshAntigravity]);

  const codexCurrent = snapshots.find((item) => item.provider === "codex") ?? snapshots[activeIndex % Math.max(1, snapshots.length)];
  const antigravityPendingInitial = selectedProvider === "antigravity"
    && antigravityLoading
    && !(antigravitySnapshot?.shortWindow || antigravitySnapshot?.weeklyWindow);
  const current = selectedProvider === "antigravity"
    ? (antigravityPendingInitial ? undefined : antigravitySnapshot ?? undefined)
    : codexCurrent;
  const displayed = (() => {
    if (!current || palettePercent === null) return current;
    const primary = getPrimaryQuota(current);
    if (primary?.kind === "short") return { ...current, shortWindow: { ...primary.window, remainingPercent: palettePercent } };
    if (primary?.kind === "weekly") return { ...current, weeklyWindow: { ...primary.window, remainingPercent: palettePercent } };
    return current;
  })();
  const activePaletteColors = paletteDraft ?? preferences.paletteColors;
  const accountThemePercent = current?.shortWindow ? clampPercent(current.shortWindow.remainingPercent) : null;
  const accountWindowTheme = useMemo<AccountWindowTheme>(() => ({
    percent: accountThemePercent,
    colors: [...activePaletteColors],
  }), [accountThemePercent, activePaletteColors]);

  useEffect(() => {
    if (!accountActive.current) return;
    void updateAccountSwitcherTheme(accountWindowTheme).catch(() => undefined);
  }, [accountWindowTheme]);

  const savePreferences = useCallback((next: WidgetPreferences) => {
    const previous = preferences;
    setPreferences(next);
    void updatePreferences(next).catch((error) => { setPreferences(previous); reportOperationError("Settings could not be saved. Previous state restored.", error); });
  }, [preferences]);

  const handleSelectProvider = useCallback((provider: ProviderId) => {
    if (provider === selectedProvider) return;
    setSelectedProvider(provider);
    if (provider === "antigravity" && accountActive.current && !accountClosing.current) {
      accountClosing.current = true;
      if (!accountOpening.current) {
        void closeAccountSwitcher().catch((error) => {
          accountClosing.current = false;
          reportOperationError("Unable to close account manager.", error);
        });
      }
    }
    if (provider === "antigravity") {
      const updatedMs = antigravitySnapshot ? new Date(antigravitySnapshot.updatedAt).getTime() : 0;
      const isStaleOnSwitch = !antigravitySnapshot
        || antigravitySnapshot.status !== "ok"
        || !Number.isFinite(updatedMs)
        || (Date.now() - updatedMs > ANTIGRAVITY_TAB_STALE_MS);
      void refreshAntigravity(isStaleOnSwitch ? "manual" : "auto");
    }
    savePreferences({ ...preferences, pinnedProvider: provider });
  }, [antigravitySnapshot, preferences, refreshAntigravity, savePreferences, selectedProvider]);

  const handleHover = useCallback((value: boolean) => {
    hoveredRef.current = value;
    setHovered(value);
    if (value) {
      clearWidgetMotionTimers();
      if (!compactRef.current && window.innerWidth > 120 && window.innerHeight > 120) {
        if (clipProgressRef.current < 1) {
          startWidgetClipSync(true);
        }
        return;
      }
      const sequence = expandSequence.current;
      const expandReady = setWidgetExpanded(true).catch((error) => {
        reportOperationError("Widget expand failed.", error);
      });
      const liftDelay = new Promise<void>((resolve) => {
        hoverExpandTimer.current = window.setTimeout(() => {
          hoverExpandTimer.current = null;
          resolve();
        }, HOVER_LIFT_MS);
      });
      void Promise.all([expandReady, liftDelay]).then(() => {
        if (expandSequence.current !== sequence || (!hoveredRef.current && !paletteActive.current)) {
          return;
        }
        expandFrame.current = window.requestAnimationFrame(() => {
          expandFrame.current = null;
          if (expandSequence.current !== sequence || (!hoveredRef.current && !paletteActive.current)) {
            return;
          }
          compactRef.current = false;
          setCompact(false);
          startWidgetClipSync(true);
        });
      });
      return;
    }
    expandSequence.current += 1;
    if (hoverExpandTimer.current !== null) {
      window.clearTimeout(hoverExpandTimer.current);
      hoverExpandTimer.current = null;
    }
    if (expandFrame.current !== null) {
      window.cancelAnimationFrame(expandFrame.current);
      expandFrame.current = null;
    }
    scheduleCollapse(true);
  }, [clearWidgetMotionTimers, scheduleCollapse, startWidgetClipSync]);

  const handlePalettePreview = useCallback(() => {
    const requestClose = () => {
      void closePalettePreview().catch((error) => {
        paletteClosing.current = false;
        reportOperationError("Unable to close color preview.", error);
      });
    };
    if (paletteActive.current) {
      if (paletteClosing.current) return;
      paletteClosing.current = true;
      if (!paletteOpening.current) requestClose();
      return;
    }
    const primary = current ? getPrimaryQuota(current) : null;
    const initial = primary ? clampPercent(primary.window.remainingPercent) : 100;
    paletteActive.current = true;
    paletteOpening.current = true;
    paletteClosing.current = false;
    clearWidgetMotionTimers();
    setPalettePercent(initial);
    compactRef.current = false;
    setCompact(false);
    void setWidgetExpanded(true).then(() => {
      if (paletteActive.current) {
        startWidgetClipSync(true);
      }
    });
    void openPalettePreview(initial).then(() => {
      paletteOpening.current = false;
      if (paletteClosing.current) requestClose();
    }).catch((error) => {
      paletteActive.current = false;
      paletteOpening.current = false;
      paletteClosing.current = false;
      setPalettePercent(null);
      reportOperationError("Unable to open color preview.", error);
    });
  }, [clearWidgetMotionTimers, current, startWidgetClipSync]);

  const handleAccount = useCallback(() => {
    const requestClose = () => {
      void closeAccountSwitcher().catch((error) => {
        accountClosing.current = false;
        reportOperationError("Unable to close account manager.", error);
      });
    };
    if (accountActive.current) {
      if (accountClosing.current) return;
      accountClosing.current = true;
      if (!accountOpening.current) requestClose();
      return;
    }
    accountActive.current = true;
    accountOpening.current = true;
    accountClosing.current = false;
    clearWidgetMotionTimers();
    compactRef.current = false;
    setCompact(false);
    void setWidgetExpanded(true).then(() => {
      if (accountActive.current) {
        startWidgetClipSync(true);
      }
    });
    void openAccountSwitcher(accountWindowTheme).then((vault) => {
      accountOpening.current = false;
      setAccountVault(vault);
      if (accountClosing.current) requestClose();
    }).catch((error) => {
      accountActive.current = false;
      accountOpening.current = false;
      accountClosing.current = false;
      reportOperationError("Unable to open account manager.", error);
    });
  }, [accountWindowTheme, clearWidgetMotionTimers, startWidgetClipSync]);

  const accountAlias = accountVault?.profiles.find((profile) => profile.isActive)?.alias;
  if (!displayed) {
    return (
      <main className={compact ? "loading-card quota-card--compact" : "loading-card"}
        onMouseEnter={() => handleHover(true)} onMouseLeave={() => handleHover(false)}
        onMouseDown={(event) => { if (event.button === 0) void startDragging(); }}>
        {!compact && (
          <div className="loading-card__header">
            {selectedProvider === "antigravity" ? (
              <div className="account-chip account-chip--static" aria-label="ANTIGRAVITY">
                <span>AGY</span>
              </div>
            ) : (
              <button className="account-chip" type="button" onClick={handleAccount}
                onMouseDown={(event) => event.stopPropagation()} aria-label={accountAlias ?? "CODEX"}>
                <span>{accountAlias ?? "CODEX"}</span><small>▾</small>
              </button>
            )}
            {!preferences.locked && (
              <ProviderSwitcher activeProvider={selectedProvider} onSelect={handleSelectProvider} language={language} />
            )}
          </div>
        )}
        <div className="quota-sync" role="status" aria-label={t.loadingQuota}>
          <div aria-hidden="true"><i /><i /><i /></div>
          {!compact && <strong>{t.loadingQuota}</strong>}
        </div>
      </main>
    );
  }

  return (
    <QuotaCard
      snapshot={displayed}
      preferences={preferences}
      providerCount={2}
      activeProvider={selectedProvider}
      onSelectProvider={handleSelectProvider}
      onPrevious={() => setActiveIndex((value) => (value - 1 + Math.max(1, snapshots.length)) % Math.max(1, snapshots.length))}
      onNext={() => setActiveIndex((value) => (value + 1) % Math.max(1, snapshots.length))}
      onTogglePin={() => savePreferences({ ...preferences, pinnedProvider: preferences.pinnedProvider ? null : displayed.provider })}
      onLanguage={() => savePreferences({ ...preferences, language: nextLanguage(language) })}
      onLock={() => { void setAlwaysOnTop(!preferences.alwaysOnTop).then((value) => setPreferences({ ...DEFAULT_PREFS, ...value, language: normalizeLanguage(value.language) })).catch((error) => reportOperationError("Always-on-top toggle failed.", error)); }}
      onDrag={() => startDragging()}
      onHover={handleHover}
      onRefresh={() => selectedProvider === "antigravity" ? refreshAntigravity("manual") : refresh("manual")}
      isConsuming={consumingProviders.has(displayed.provider)}
      palettePreviewActive={palettePercent !== null}
      onPalettePreview={handlePalettePreview}
      accountAlias={accountAlias ?? null}
      onAccount={selectedProvider === "antigravity" ? undefined : handleAccount}
      tokenUsage={tokenUsage}
      tokenUsageStatus={tokenUsageStatus}
      conversationTokenUsage={conversationTokenUsage}
      paletteColors={activePaletteColors}
      compact={compact}
      hovered={hovered}
    />
  );
}
