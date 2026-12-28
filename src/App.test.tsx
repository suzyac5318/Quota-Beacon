// @vitest-environment jsdom

import { act, fireEvent, render, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App";
import { fetchAntigravitySnapshot, fetchCachedSnapshots, fetchSnapshots, fetchStartupBootstrap, getPreferences, setWidgetClipProgress, setWidgetExpanded, updatePreferences } from "./lib/bridge";
import type { ProviderSnapshot, WidgetPreferences } from "./types";

const preferences: WidgetPreferences = {
  locked: false,
  alwaysOnTop: true,
  pinnedProvider: null,
  autoRotateSeconds: 12,
  language: "zh-CN",
  paletteColors: ["#eb5b58", "#f1a06f", "#f5d98f", "#e3f4b8", "#b9e4c9"],
};

const snapshot: ProviderSnapshot = {
  provider: "codex",
  displayName: "CODEX",
  plan: "PRO",
  shortWindow: { remainingPercent: 74, resetsAt: null, windowSeconds: 18_000 },
  weeklyWindow: { remainingPercent: 42, resetsAt: null, windowSeconds: 604_800 },
  resetCredits: 0,
  resetCreditExpiresAt: [],
  updatedAt: new Date().toISOString(),
  status: "ok",
  message: null,
};

const antigravitySnapshot: ProviderSnapshot = {
  provider: "antigravity",
  displayName: "ANTIGRAVITY",
  plan: "AI",
  shortWindow: { remainingPercent: 75, resetsAt: null, windowSeconds: 18_000 },
  weeklyWindow: { remainingPercent: 87, resetsAt: null, windowSeconds: 604_800 },
  resetCredits: null,
  resetCreditExpiresAt: [],
  modelPools: [
    {
      id: "gemini-models",
      name: "Gemini Models",
      shortWindow: { remainingPercent: 90, resetsAt: null, windowSeconds: 18_000 },
      weeklyWindow: { remainingPercent: 97, resetsAt: null, windowSeconds: 604_800 },
    },
    {
      id: "claude-and-gpt-models",
      name: "Claude and GPT models",
      shortWindow: { remainingPercent: 75, resetsAt: null, windowSeconds: 18_000 },
      weeklyWindow: { remainingPercent: 87, resetsAt: null, windowSeconds: 604_800 },
    },
  ],
  updatedAt: new Date().toISOString(),
  status: "ok",
  message: null,
};

const accountHarness = vi.hoisted(() => ({
  handlers: null as null | { onSwitched?: () => void; onClosed?: () => void; onError?: (message: string) => void },
  desktopHandlers: null as null | {
    onRefresh: (mode: "auto" | "manual" | "account-relogin") => void;
    onFocusLost: () => void;
    onAntigravitySnapshot?: (value: ProviderSnapshot) => void;
    onAntigravityAccountChanged?: () => void;
    onSnapshotsUpdated?: (values: ProviderSnapshot[]) => void;
  },
}));

vi.mock("./lib/accounts", () => ({
  closeAccountSwitcher: vi.fn(async () => {}),
  getAccountVault: vi.fn(async () => ({ profiles: [], activeProfileId: null, hasCurrentLogin: true, currentLoginSaved: false })),
  listenAccountEvents: vi.fn(async (handlers: { onSwitched?: () => void; onClosed?: () => void; onError?: (message: string) => void }) => {
    accountHarness.handlers = handlers;
    return () => {};
  }),
  openAccountSwitcher: vi.fn(async () => ({ profiles: [], activeProfileId: null, hasCurrentLogin: true, currentLoginSaved: false })),
  updateAccountSwitcherTheme: vi.fn(async () => {}),
}));

vi.mock("./lib/bridge", () => ({
  closePalettePreview: vi.fn(async () => {}),
  fetchAntigravitySnapshot: vi.fn(async () => antigravitySnapshot),
  fetchCachedAntigravitySnapshot: vi.fn(async () => null),
  fetchCachedSnapshots: vi.fn(async () => []),
  fetchConversationTokenUsage: vi.fn(async () => ({ conversationId: null, totalTokens: null })),
  fetchSnapshots: vi.fn(),
  fetchStartupBootstrap: vi.fn(async () => null),
  fetchTokenUsage: vi.fn(async () => ({
    inputTokens: 0,
    cachedInputTokens: 0,
    outputTokens: 0,
    reasoningOutputTokens: 0,
    totalTokens: 0,
    sessionCount: 0,
    updatedAt: new Date().toISOString(),
  })),
  getPreferences: vi.fn(async () => preferences),
  listenDesktopEvents: vi.fn(async (handlers: {
    onRefresh: (mode: "auto" | "manual" | "account-relogin") => void;
    onFocusLost: () => void;
    onSnapshotsUpdated?: (values: ProviderSnapshot[]) => void;
  }) => {
    accountHarness.desktopHandlers = handlers;
    return () => {};
  }),
  listenPalettePreview: vi.fn(async () => () => {}),
  openPalettePreview: vi.fn(async () => {}),
  setAlwaysOnTop: vi.fn(async () => preferences),
  setWidgetClip: vi.fn(async () => {}),
  setWidgetClipProgress: vi.fn(async () => {}),
  setWidgetExpanded: vi.fn(async () => {}),
  startDragging: vi.fn(async () => {}),
  syncWidgetCssScale: vi.fn(async () => {}),
  updatePreferences: vi.fn(async () => {}),
}));

describe("quota refresh coordination", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.mocked(getPreferences).mockResolvedValue(preferences);
    vi.mocked(fetchAntigravitySnapshot).mockResolvedValue(antigravitySnapshot);
    accountHarness.handlers = null;
    accountHarness.desktopHandlers = null;
  });

  it("keeps a startup settings fallback out of the quota status UI", async () => {
    const warning = vi.spyOn(console, "warn").mockImplementation(() => {});
    vi.mocked(fetchSnapshots).mockResolvedValueOnce([snapshot]);
    vi.mocked(getPreferences).mockRejectedValue(new Error("temporary invoke failure"));

    const view = render(<App />);
    await waitFor(() => expect(getPreferences).toHaveBeenCalledTimes(3));

    expect(view.container.querySelector(".quota-card--ok")).not.toBeNull();
    expect(view.container.querySelector(".operation-notice")).toBeNull();
    expect(warning).toHaveBeenCalledWith(
      "Unable to read settings; continuing with defaults.",
      expect.any(Error),
    );
    warning.mockRestore();
    view.unmount();
  });

  it("keeps internal operation failures out of the floating widget", async () => {
    const warning = vi.spyOn(console, "warn").mockImplementation(() => {});
    vi.mocked(fetchSnapshots).mockResolvedValueOnce([snapshot]);

    const view = render(<App />);
    await waitFor(() => expect(accountHarness.handlers).not.toBeNull());

    act(() => accountHarness.handlers?.onError?.("Temporary account window failure"));

    expect(view.container.querySelector(".operation-notice")).toBeNull();
    expect(view.queryByText("Temporary account window failure")).toBeNull();
    expect(warning).toHaveBeenCalledWith("Temporary account window failure", undefined);
    warning.mockRestore();
    view.unmount();
  });

  it("coalesces focus refreshes and does not refresh quota on hover", async () => {
    let resolveSnapshots!: (value: ProviderSnapshot[]) => void;
    const pending = new Promise<ProviderSnapshot[]>((resolve) => {
      resolveSnapshots = resolve;
    });
    vi.mocked(fetchSnapshots).mockReturnValueOnce(pending);

    const view = render(<App />);
    await waitFor(() => expect(fetchSnapshots).toHaveBeenCalledTimes(1));

    fireEvent.focus(window);
    fireEvent.focus(window);
    expect(fetchSnapshots).toHaveBeenCalledTimes(1);

    await act(async () => resolveSnapshots([snapshot]));
    const card = view.container.querySelector("main");
    expect(card).not.toBeNull();
    fireEvent.mouseEnter(card!);
    expect(fetchSnapshots).toHaveBeenCalledTimes(1);
    view.unmount();
  });

  it("shows the persisted quota while the first live refresh is pending", async () => {
    const { fetchCachedSnapshots } = await import("./lib/bridge");
    let resolveSnapshots!: (value: ProviderSnapshot[]) => void;
    vi.mocked(fetchCachedSnapshots).mockResolvedValueOnce([{ ...snapshot, status: "stale", message: "Updating latest quota." }]);
    vi.mocked(fetchSnapshots).mockReturnValueOnce(new Promise<ProviderSnapshot[]>((resolve) => {
      resolveSnapshots = resolve;
    }));

    const view = render(<App />);
    await waitFor(() => expect(view.getAllByText("74")).toHaveLength(2));
    expect(view.container.querySelector(".quota-card--stale")).not.toBeNull();

    await act(async () => resolveSnapshots([snapshot]));
    await waitFor(() => expect(view.container.querySelector(".quota-card--ok")).not.toBeNull());
    view.unmount();
  });

  it("applies prewarmed Codex snapshot pushes and initial conversation usage on startup", async () => {
    const { fetchCachedSnapshots, fetchConversationTokenUsage } = await import("./lib/bridge");
    vi.mocked(fetchCachedSnapshots).mockResolvedValueOnce([{ ...snapshot, status: "stale", message: "Updating latest quota." }]);
    vi.mocked(fetchConversationTokenUsage).mockResolvedValueOnce({ conversationId: "thread-live", totalTokens: 12_345 });
    vi.mocked(fetchSnapshots).mockReturnValueOnce(new Promise<ProviderSnapshot[]>(() => {}));

    const view = render(<App />);
    await waitFor(() => expect(view.container.querySelector(".quota-card--stale")).not.toBeNull());
    await waitFor(() => expect(view.container.querySelector(".token-current strong")?.textContent).toBe("12.3K"));
    await waitFor(() => expect(accountHarness.desktopHandlers?.onSnapshotsUpdated).toBeTypeOf("function"));

    act(() => accountHarness.desktopHandlers?.onSnapshotsUpdated?.([{
      ...snapshot,
      shortWindow: { ...snapshot.shortWindow!, remainingPercent: 88 },
    }]));
    await waitFor(() => expect(view.container.querySelector(".quota-card--ok")).not.toBeNull());
    expect(view.getByRole("progressbar").getAttribute("aria-valuenow")).toBe("88");
    view.unmount();
  });

  it("clears the previous account quota and refreshes after an account switch", async () => {
    let resolveNext!: (value: ProviderSnapshot[]) => void;
    const nextSnapshot = { ...snapshot, shortWindow: { ...snapshot.shortWindow!, remainingPercent: 63 } };
    vi.mocked(fetchSnapshots)
      .mockResolvedValueOnce([snapshot])
      .mockReturnValueOnce(new Promise<ProviderSnapshot[]>((resolve) => { resolveNext = resolve; }));

    const view = render(<App />);
    await waitFor(() => expect(view.getAllByText("74")).toHaveLength(2));
    await waitFor(() => expect(accountHarness.handlers).not.toBeNull());

    act(() => accountHarness.handlers?.onSwitched?.());
    await waitFor(() => expect(view.container.querySelector(".loading-card")).not.toBeNull());
    expect(view.getByText("正在读取额度")).not.toBeNull();
    expect(view.queryByText("74")).toBeNull();
    expect(view.getByRole("button", { name: "CODEX" })).not.toBeNull();
    expect(fetchSnapshots).toHaveBeenCalledTimes(2);

    await act(async () => resolveNext([nextSnapshot]));
    await waitFor(() => expect(view.getAllByText("63")).toHaveLength(2));
    view.unmount();
  });

  it("waits for the pending request before checking the active account cache after relogin", async () => {
    let resolveInitial!: (value: ProviderSnapshot[]) => void;
    const refreshedSnapshot = { ...snapshot, shortWindow: { ...snapshot.shortWindow!, remainingPercent: 63 } };
    vi.mocked(fetchSnapshots)
      .mockReturnValueOnce(new Promise<ProviderSnapshot[]>((resolve) => { resolveInitial = resolve; }))
      .mockResolvedValueOnce([refreshedSnapshot]);

    const view = render(<App />);
    await waitFor(() => expect(fetchSnapshots).toHaveBeenCalledTimes(1));
    await waitFor(() => expect(accountHarness.desktopHandlers).not.toBeNull());

    act(() => accountHarness.desktopHandlers?.onRefresh("account-relogin"));
    expect(fetchSnapshots).toHaveBeenCalledTimes(1);

    await act(async () => resolveInitial([snapshot]));
    await waitFor(() => expect(fetchSnapshots).toHaveBeenCalledTimes(2));
    expect(fetchSnapshots).toHaveBeenLastCalledWith(false);
    await waitFor(() => expect(view.getByRole("progressbar").getAttribute("aria-valuenow")).toBe("63"));
    view.unmount();
  });

  it("coalesces rapid switches while old quota is pending", async () => {
    let finish!: (values: ProviderSnapshot[]) => void;
    vi.mocked(fetchSnapshots)
      .mockReturnValueOnce(new Promise((resolve) => { finish = resolve; }))
      .mockResolvedValueOnce([{ ...snapshot, shortWindow: { ...snapshot.shortWindow!, remainingPercent: 17 } }]);
    const view = render(<App />);
    await waitFor(() => expect(accountHarness.handlers).not.toBeNull());
    act(() => {
      accountHarness.handlers?.onSwitched?.();
      accountHarness.handlers?.onSwitched?.();
    });
    await act(async () => finish([snapshot]));
    await waitFor(() => expect(view.getByRole("progressbar").getAttribute("aria-valuenow")).toBe("17"));
    expect(fetchSnapshots).toHaveBeenCalledTimes(2);
    expect(view.queryByText("74")).toBeNull();
    view.unmount();
  });

  it("toggles the account switcher from the account button", async () => {
    const { closeAccountSwitcher, openAccountSwitcher } = await import("./lib/accounts");
    vi.mocked(fetchSnapshots).mockResolvedValue([snapshot]);
    const view = render(<App />);
    await waitFor(() => expect(view.getAllByText("74")).toHaveLength(2));

    const accountButton = view.getByRole("button", { name: "CODEX · PRO" });
    fireEvent.click(accountButton);
    await waitFor(() => expect(openAccountSwitcher).toHaveBeenCalledTimes(1));
    expect(openAccountSwitcher).toHaveBeenCalledWith({ percent: 74, colors: preferences.paletteColors });
    fireEvent.click(accountButton);
    await waitFor(() => expect(closeAccountSwitcher).toHaveBeenCalledTimes(1));
    view.unmount();
  });

  it("closes the account switcher when the app loses focus", async () => {
    const { closeAccountSwitcher } = await import("./lib/accounts");
    vi.mocked(fetchSnapshots).mockResolvedValue([snapshot]);
    const view = render(<App />);
    await waitFor(() => expect(view.getAllByText("74")).toHaveLength(2));
    await waitFor(() => expect(accountHarness.desktopHandlers).not.toBeNull());

    fireEvent.click(view.getByRole("button", { name: "CODEX · PRO" }));
    await waitFor(() => expect(accountHarness.handlers).not.toBeNull());
    act(() => accountHarness.desktopHandlers?.onFocusLost());
    await waitFor(() => expect(closeAccountSwitcher).toHaveBeenCalledTimes(1));
    view.unmount();
  });

  it("closes the account switcher when another widget area is pressed", async () => {
    const { closeAccountSwitcher, openAccountSwitcher } = await import("./lib/accounts");
    vi.mocked(fetchSnapshots).mockResolvedValue([snapshot]);
    const view = render(<App />);
    await waitFor(() => expect(view.getAllByText("74")).toHaveLength(2));

    fireEvent.click(view.getByRole("button", { name: "CODEX · PRO" }));
    await waitFor(() => expect(openAccountSwitcher).toHaveBeenCalledTimes(1));
    fireEvent.pointerDown(view.getByRole("progressbar"));
    await waitFor(() => expect(closeAccountSwitcher).toHaveBeenCalledTimes(1));
    view.unmount();
  });

  it("switches between Codex and Antigravity via the top dual-icon pill and persists the selection", async () => {
    vi.mocked(fetchSnapshots).mockResolvedValue([snapshot]);
    const view = render(<App />);
    await waitFor(() => expect(view.getAllByText("74")).toHaveLength(2));

    const antigravityButton = view.getByRole("button", { name: "切换到反重力" });
    fireEvent.click(antigravityButton);

    await waitFor(() => expect(view.getByRole("progressbar").getAttribute("aria-valuenow")).toBe("75"));
    expect(view.getByText("Gemini")).not.toBeNull();
    expect(view.getByText("Claude / GPT")).not.toBeNull();
    expect(updatePreferences).toHaveBeenCalledWith(expect.objectContaining({ pinnedProvider: "antigravity" }));

    const codexButton = view.getByRole("button", { name: "切换到 Codex" });
    fireEvent.click(codexButton);
    await waitFor(() => expect(view.getByRole("progressbar").getAttribute("aria-valuenow")).toBe("74"));
    expect(updatePreferences).toHaveBeenCalledWith(expect.objectContaining({ pinnedProvider: "codex" }));
    view.unmount();
  });

  it("shows the cached Antigravity snapshot on startup without flashing loading state when preferences resolve first", async () => {
    const { fetchCachedAntigravitySnapshot } = await import("./lib/bridge");
    let resolveAgy!: (value: ProviderSnapshot) => void;
    const cachedAgy: ProviderSnapshot = { ...antigravitySnapshot, status: "stale", message: "Updating latest quota." };
    vi.mocked(getPreferences).mockResolvedValueOnce({ ...preferences, pinnedProvider: "antigravity" });
    vi.mocked(fetchSnapshots).mockResolvedValue([snapshot]);
    vi.mocked(fetchCachedAntigravitySnapshot).mockImplementationOnce(
      () => new Promise<ProviderSnapshot | null>((resolve) => {
        window.setTimeout(() => resolve(cachedAgy), 20);
      }),
    );
    vi.mocked(fetchAntigravitySnapshot).mockReturnValueOnce(new Promise<ProviderSnapshot>((resolve) => {
      resolveAgy = resolve;
    }));

    const view = render(<App />);
    await waitFor(() => expect(view.getByRole("progressbar").getAttribute("aria-valuenow")).toBe("75"));
    expect(view.container.querySelector(".quota-card--stale")).not.toBeNull();
    expect(view.container.querySelector(".loading-card")).toBeNull();
    expect(view.queryByText("正在读取额度")).toBeNull();

    await act(async () => resolveAgy(antigravitySnapshot));
    await waitFor(() => expect(view.container.querySelector(".quota-card--ok")).not.toBeNull());
    view.unmount();
  });

  it("shows loading state instead of an error while initial Antigravity fetch is still in flight", async () => {
    let resolveAgy!: (value: ProviderSnapshot) => void;
    vi.mocked(fetchSnapshots).mockResolvedValue([snapshot]);
    vi.mocked(fetchAntigravitySnapshot).mockReturnValueOnce(new Promise<ProviderSnapshot>((resolve) => {
      resolveAgy = resolve;
    }));

    const view = render(<App />);
    await waitFor(() => expect(view.getByRole("progressbar").getAttribute("aria-valuenow")).toBe("74"));

    fireEvent.click(view.getByRole("button", { name: "切换到反重力" }));
    expect(view.getByRole("status", { name: "正在读取额度" })).not.toBeNull();
    expect(view.queryByText("暂时无法读取")).toBeNull();

    await act(async () => resolveAgy(antigravitySnapshot));
    await waitFor(() => expect(view.getByRole("progressbar").getAttribute("aria-valuenow")).toBe("75"));
    view.unmount();
  });

  it("waits for window resize completion before starting clip and card expansion", async () => {
    const originalWidth = window.innerWidth;
    const originalHeight = window.innerHeight;
    Object.defineProperty(window, "innerWidth", { configurable: true, value: 100 });
    Object.defineProperty(window, "innerHeight", { configurable: true, value: 100 });
    const rafSpy = vi.spyOn(window, "requestAnimationFrame").mockImplementation((cb) => {
      return window.setTimeout(() => cb(performance.now()), 0);
    });
    let resolveExpand!: () => void;
    vi.mocked(setWidgetExpanded).mockReturnValueOnce(new Promise<void>((resolve) => {
      resolveExpand = resolve;
    }));
    vi.mocked(fetchSnapshots).mockResolvedValue([snapshot]);

    const view = render(<App />);
    await waitFor(() => expect(view.getByRole("progressbar").getAttribute("aria-valuenow")).toBe("74"));
    const card = view.container.querySelector("main")!;
    let currentCardSize = 80;
    const rectSpy = vi.spyOn(card, "getBoundingClientRect").mockImplementation(() => ({
      x: 0,
      y: 0,
      top: 0,
      left: 0,
      right: currentCardSize,
      bottom: currentCardSize,
      width: currentCardSize,
      height: currentCardSize,
      toJSON: () => ({}),
    }));
    expect(card.classList.contains("quota-card--compact")).toBe(true);

    fireEvent.mouseEnter(card);
    await new Promise((resolve) => window.setTimeout(resolve, 60));

    expect(setWidgetExpanded).toHaveBeenCalledWith(true);
    expect(vi.mocked(setWidgetClipProgress).mock.calls.every(([progress]) => progress === 0)).toBe(true);
    expect(card.classList.contains("quota-card--compact")).toBe(true);

    vi.mocked(setWidgetClipProgress).mockClear();
    await act(async () => {
      Object.defineProperty(window, "innerWidth", { configurable: true, value: 320 });
      Object.defineProperty(window, "innerHeight", { configurable: true, value: 320 });
      resolveExpand();
      await new Promise((resolve) => window.setTimeout(resolve, 25));
    });

    expect(card.classList.contains("quota-card--compact")).toBe(false);
    expect(vi.mocked(setWidgetClipProgress).mock.calls.every(([progress]) => progress === 0)).toBe(true);

    const sequence = [140, 200, 260, 320, 320, 320];
    for (const size of sequence) {
      currentCardSize = size;
      await act(async () => {
        await new Promise((resolve) => window.setTimeout(resolve, 10));
      });
    }

    await waitFor(() => expect(setWidgetClipProgress).toHaveBeenCalledWith(1));
    const progressed = vi.mocked(setWidgetClipProgress).mock.calls.map(([progress]) => progress);
    expect(progressed.some((progress) => progress > 0 && progress < 1)).toBe(true);
    expect(progressed[progressed.length - 1]).toBe(1);

    rectSpy.mockRestore();
    rafSpy.mockRestore();
    Object.defineProperty(window, "innerWidth", { configurable: true, value: originalWidth });
    Object.defineProperty(window, "innerHeight", { configurable: true, value: originalHeight });
    view.unmount();
  });

  it("cancels expansion when the pointer leaves before window resize completes", async () => {
    const originalWidth = window.innerWidth;
    const originalHeight = window.innerHeight;
    Object.defineProperty(window, "innerWidth", { configurable: true, value: 100 });
    Object.defineProperty(window, "innerHeight", { configurable: true, value: 100 });
    const rafSpy = vi.spyOn(window, "requestAnimationFrame").mockImplementation((cb) => {
      return window.setTimeout(() => cb(performance.now()), 0);
    });
    let resolveExpand!: () => void;
    vi.mocked(setWidgetExpanded).mockReturnValueOnce(new Promise<void>((resolve) => {
      resolveExpand = resolve;
    }));
    vi.mocked(fetchSnapshots).mockResolvedValue([snapshot]);

    const view = render(<App />);
    await waitFor(() => expect(view.getByRole("progressbar").getAttribute("aria-valuenow")).toBe("74"));
    const card = view.container.querySelector("main")!;
    expect(card.classList.contains("quota-card--compact")).toBe(true);

    fireEvent.mouseEnter(card);
    await new Promise((resolve) => window.setTimeout(resolve, 60));
    fireEvent.mouseLeave(card);

    await act(async () => {
      Object.defineProperty(window, "innerWidth", { configurable: true, value: 320 });
      Object.defineProperty(window, "innerHeight", { configurable: true, value: 320 });
      resolveExpand();
      await new Promise((resolve) => window.setTimeout(resolve, 20));
    });

    expect(vi.mocked(setWidgetClipProgress).mock.calls.every(([progress]) => progress === 0)).toBe(true);
    expect(card.classList.contains("quota-card--compact")).toBe(true);

    rafSpy.mockRestore();
    Object.defineProperty(window, "innerWidth", { configurable: true, value: originalWidth });
    Object.defineProperty(window, "innerHeight", { configurable: true, value: originalHeight });
    view.unmount();
  });

  it("hydrates startup state in a single bootstrap call without flashing loading card", async () => {
    const cachedAgy: ProviderSnapshot = { ...antigravitySnapshot, status: "stale", message: "Updating latest quota." };
    const cachedCodex: ProviderSnapshot = { ...snapshot, status: "stale", message: "Updating latest quota." };
    vi.mocked(fetchStartupBootstrap).mockResolvedValueOnce({
      preferences: { ...preferences, pinnedProvider: "antigravity" },
      codexSnapshots: [cachedCodex],
      antigravitySnapshot: cachedAgy,
      conversationTokenUsage: { conversationId: "boot-thread", totalTokens: 888 },
      accountVault: { profiles: [], activeProfileId: null, hasCurrentLogin: true, currentLoginSaved: false },
    });
    vi.mocked(fetchSnapshots).mockReturnValueOnce(new Promise<ProviderSnapshot[]>(() => {}));
    vi.mocked(fetchAntigravitySnapshot).mockReturnValueOnce(new Promise<ProviderSnapshot>(() => {}));

    const view = render(<App />);
    await waitFor(() => expect(view.getByRole("progressbar").getAttribute("aria-valuenow")).toBe("75"));
    expect(view.container.querySelector(".quota-card--stale")).not.toBeNull();
    expect(view.container.querySelector(".loading-card")).toBeNull();
    expect(getPreferences).not.toHaveBeenCalled();
    view.unmount();
  });

  it("shows the target account's persisted cache immediately after an account switch", async () => {
    let resolveNext!: (value: ProviderSnapshot[]) => void;
    const cachedNext: ProviderSnapshot = {
      ...snapshot,
      shortWindow: { ...snapshot.shortWindow!, remainingPercent: 63 },
      status: "stale",
      message: "Updating latest quota.",
    };
    const liveNext: ProviderSnapshot = {
      ...snapshot,
      shortWindow: { ...snapshot.shortWindow!, remainingPercent: 65 },
      status: "ok",
    };
    vi.mocked(fetchSnapshots)
      .mockResolvedValueOnce([snapshot])
      .mockReturnValueOnce(new Promise<ProviderSnapshot[]>((resolve) => { resolveNext = resolve; }));
    vi.mocked(fetchCachedSnapshots)
      .mockResolvedValueOnce([])
      .mockResolvedValueOnce([cachedNext]);

    const view = render(<App />);
    await waitFor(() => expect(view.getAllByText("74")).toHaveLength(2));
    await waitFor(() => expect(accountHarness.handlers).not.toBeNull());

    act(() => accountHarness.handlers?.onSwitched?.());
    await waitFor(() => expect(view.getAllByText("63")).toHaveLength(2));
    expect(view.queryByText("74")).toBeNull();
    expect(view.container.querySelector(".quota-card--stale")).not.toBeNull();

    await act(async () => resolveNext([liveNext]));
    await waitFor(() => expect(view.getByRole("progressbar").getAttribute("aria-valuenow")).toBe("65"));
    expect(view.container.querySelector(".quota-card--ok")).not.toBeNull();
    view.unmount();
  });

  it("clears old Antigravity quota immediately on account change and displays new snapshot when pushed", async () => {
    vi.mocked(getPreferences).mockResolvedValueOnce({ ...preferences, pinnedProvider: "antigravity" });
    vi.mocked(fetchSnapshots).mockResolvedValue([snapshot]);
    vi.mocked(fetchAntigravitySnapshot).mockResolvedValueOnce(antigravitySnapshot);

    const view = render(<App />);
    await waitFor(() => expect(view.getByRole("progressbar").getAttribute("aria-valuenow")).toBe("75"));
    await waitFor(() => expect(accountHarness.desktopHandlers?.onAntigravityAccountChanged).toBeTypeOf("function"));

    act(() => accountHarness.desktopHandlers?.onAntigravityAccountChanged?.());
    await waitFor(() => expect(view.container.querySelector(".loading-card")).not.toBeNull());
    expect(view.queryByRole("progressbar")).toBeNull();

    const nextAgy: ProviderSnapshot = {
      ...antigravitySnapshot,
      shortWindow: { ...antigravitySnapshot.shortWindow!, remainingPercent: 41 },
      modelPools: [
        {
          id: "gemini-models",
          name: "Gemini Models",
          shortWindow: { remainingPercent: 41, resetsAt: null, windowSeconds: 18_000 },
          weeklyWindow: { remainingPercent: 80, resetsAt: null, windowSeconds: 604_800 },
        },
      ],
    };
    act(() => accountHarness.desktopHandlers?.onAntigravitySnapshot?.(nextAgy));
    await waitFor(() => expect(view.getByRole("progressbar").getAttribute("aria-valuenow")).toBe("41"));
    expect(view.container.querySelector(".loading-card")).toBeNull();
    view.unmount();
  });

  it("applies backend snapshots-updated push after an account switch", async () => {
    let resolveNext!: (value: ProviderSnapshot[]) => void;
    const pushedNext: ProviderSnapshot = {
      ...snapshot,
      shortWindow: { ...snapshot.shortWindow!, remainingPercent: 29 },
      status: "ok",
    };
    vi.mocked(fetchSnapshots)
      .mockResolvedValueOnce([snapshot])
      .mockReturnValueOnce(new Promise<ProviderSnapshot[]>((resolve) => { resolveNext = resolve; }));

    const view = render(<App />);
    await waitFor(() => expect(view.getAllByText("74")).toHaveLength(2));
    await waitFor(() => expect(accountHarness.handlers).not.toBeNull());
    await waitFor(() => expect(accountHarness.desktopHandlers?.onSnapshotsUpdated).toBeTypeOf("function"));

    act(() => accountHarness.handlers?.onSwitched?.());
    await waitFor(() => expect(view.container.querySelector(".loading-card")).not.toBeNull());

    act(() => accountHarness.desktopHandlers?.onSnapshotsUpdated?.([pushedNext]));
    await waitFor(() => expect(view.getByRole("progressbar").getAttribute("aria-valuenow")).toBe("29"));
    expect(view.container.querySelector(".quota-card--ok")).not.toBeNull();

    await act(async () => resolveNext([pushedNext]));
    view.unmount();
  });

  it("coalesces in-flight widget clip progress updates and always delivers the final state", async () => {
    const originalWidth = window.innerWidth;
    const originalHeight = window.innerHeight;
    Object.defineProperty(window, "innerWidth", { configurable: true, value: 100 });
    Object.defineProperty(window, "innerHeight", { configurable: true, value: 100 });
    const rafSpy = vi.spyOn(window, "requestAnimationFrame").mockImplementation((cb) => {
      return window.setTimeout(() => cb(performance.now()), 0);
    });
    const resolvers: Array<() => void> = [];
    vi.mocked(setWidgetClipProgress).mockImplementation(() => new Promise<void>((resolve) => {
      resolvers.push(resolve);
    }));
    let resolveExpand!: () => void;
    vi.mocked(setWidgetExpanded).mockReturnValueOnce(new Promise<void>((resolve) => {
      resolveExpand = resolve;
    }));
    vi.mocked(fetchSnapshots).mockResolvedValue([snapshot]);

    const view = render(<App />);
    await waitFor(() => expect(view.getByRole("progressbar").getAttribute("aria-valuenow")).toBe("74"));
    const card = view.container.querySelector("main")!;
    let currentCardSize = 80;
    const rectSpy = vi.spyOn(card, "getBoundingClientRect").mockImplementation(() => ({
      x: 0,
      y: 0,
      top: 0,
      left: 0,
      right: currentCardSize,
      bottom: currentCardSize,
      width: currentCardSize,
      height: currentCardSize,
      toJSON: () => ({}),
    }));

    // Flush the initial mount sync call so clipSyncInFlight starts idle.
    while (resolvers.length > 0) {
      await act(async () => {
        resolvers.shift()?.();
        await Promise.resolve();
      });
    }
    vi.mocked(setWidgetClipProgress).mockClear();

    fireEvent.mouseEnter(card);
    await new Promise((resolve) => window.setTimeout(resolve, 60));

    await act(async () => {
      Object.defineProperty(window, "innerWidth", { configurable: true, value: 320 });
      Object.defineProperty(window, "innerHeight", { configurable: true, value: 320 });
      resolveExpand();
      await new Promise((resolve) => window.setTimeout(resolve, 20));
    });

    // Advance card sizes rapidly while the first in-flight IPC has not resolved yet.
    const sequence = [120, 160, 200, 240, 280, 320, 320, 320];
    for (const size of sequence) {
      currentCardSize = size;
      await act(async () => {
        await new Promise((resolve) => window.setTimeout(resolve, 10));
      });
    }

    // Only 1 IPC call should be active concurrently while previous one is unresolved.
    expect(vi.mocked(setWidgetClipProgress).mock.calls).toHaveLength(1);
    const firstSent = vi.mocked(setWidgetClipProgress).mock.calls[0][0];
    expect(firstSent).toBeGreaterThan(0);
    expect(firstSent).toBeLessThan(1);

    // Resolving in-flight IPC drains the latest coalesced value directly to 1.
    while (resolvers.length > 0) {
      await act(async () => {
        resolvers.shift()?.();
        await Promise.resolve();
      });
    }

    const sent = vi.mocked(setWidgetClipProgress).mock.calls.map(([progress]) => progress);
    expect(sent[sent.length - 1]).toBe(1);
    expect(sent.length).toBeLessThanOrEqual(2);

    rectSpy.mockRestore();
    rafSpy.mockRestore();
    Object.defineProperty(window, "innerWidth", { configurable: true, value: originalWidth });
    Object.defineProperty(window, "innerHeight", { configurable: true, value: originalHeight });
    view.unmount();
  });
});
