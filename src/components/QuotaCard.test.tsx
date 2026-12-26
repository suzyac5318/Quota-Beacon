// @vitest-environment jsdom

import { cleanup, fireEvent, render } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { ProviderSnapshot, WidgetPreferences } from "../types";
import { QuotaCard } from "./QuotaCard";

const snapshot: ProviderSnapshot = {
  provider: "codex",
  displayName: "CODEX",
  plan: "PLUS",
  shortWindow: { remainingPercent: 72, resetsAt: null, windowSeconds: 18_000 },
  weeklyWindow: { remainingPercent: 84, resetsAt: null, windowSeconds: 604_800 },
  resetCredits: 0,
  updatedAt: "2026-07-13T00:00:00Z",
  status: "ok",
  message: null,
};

const preferences: WidgetPreferences = {
  locked: false,
  alwaysOnTop: true,
  pinnedProvider: null,
  autoRotateSeconds: 12,
  language: "zh-CN",
  paletteColors: ["#ff0000", "#ff9900", "#ffee00", "#aadd88", "#33aa66"],
};

const callbacks = {
  onPrevious: vi.fn(),
  onNext: vi.fn(),
  onTogglePin: vi.fn(),
  onLock: vi.fn(),
  onLanguage: vi.fn(),
  onDrag: vi.fn(),
  onHover: vi.fn(),
};

afterEach(cleanup);

describe("QuotaCard content layers", () => {
  it("distinguishes missing data, zero and a previous local total", () => {
    vi.stubGlobal("matchMedia", vi.fn(() => ({ matches: true })));
    const props = { snapshot, preferences, providerCount: 1, compact: false, ...callbacks };
    const view = render(<QuotaCard {...props} tokenUsageStatus="unavailable" />);
    expect(view.getAllByText("暂无")).toHaveLength(2);
    const total = { totalTokens: 12345, inputTokens: 0, outputTokens: 0, cachedInputTokens: 0,
      reasoningOutputTokens: 0, sessionCount: 1, updatedAt: snapshot.updatedAt! };
    view.rerender(<QuotaCard {...props} tokenUsageStatus="unavailable" tokenUsage={total}
      conversationTokenUsage={{ conversationId: "one", totalTokens: 0 }} />);
    expect(view.getByText("上次统计")).not.toBeNull();
    expect(view.getByText("12.3K")).not.toBeNull();
    expect(view.container.querySelector(".token-current strong")?.textContent).toBe("0");
  });

  it("keeps an older Codex startup cache visible while warming, but still expires failed stale data", () => {
    const oldUpdatedAt = new Date(Date.now() - 2 * 60 * 60_000).toISOString();
    const props = { preferences, providerCount: 1, compact: false, ...callbacks };
    const warmingSnapshot: ProviderSnapshot = {
      ...snapshot,
      updatedAt: oldUpdatedAt,
      status: "stale",
      message: "Updating latest quota.",
    };
    const view = render(<QuotaCard {...props} snapshot={warmingSnapshot} />);
    expect(view.getByRole("progressbar").getAttribute("aria-valuenow")).toBe("72");
    expect(view.container.querySelector(".error-state")).toBeNull();

    const failedSnapshot: ProviderSnapshot = {
      ...snapshot,
      updatedAt: oldUpdatedAt,
      status: "stale",
      message: "Refresh failed. Please try again later.",
    };
    view.rerender(<QuotaCard {...props} snapshot={failedSnapshot} />);
    expect(view.container.querySelector(".error-state")).not.toBeNull();
  });

  it("keeps collapsed and expanded content mounted while the card reverses direction", () => {
    vi.stubGlobal("matchMedia", vi.fn(() => ({ matches: true })));
    const conversationTokenUsage = { conversationId: "thread-1", totalTokens: 12_345 };
    const view = render(<QuotaCard snapshot={snapshot} preferences={preferences} providerCount={1} conversationTokenUsage={conversationTokenUsage} compact {...callbacks} />);
    const collapsed = view.container.querySelector(".collapsed-content");
    const expanded = view.container.querySelector(".expanded-content");

    expect(collapsed).not.toBeNull();
    expect(expanded).not.toBeNull();
    expect(view.container.querySelector(".quota-card--compact")).not.toBeNull();
    expect(view.getByText("当前窗口使用量")).not.toBeNull();
    expect(view.getByText("12.3K")).not.toBeNull();

    view.rerender(<QuotaCard snapshot={snapshot} preferences={preferences} providerCount={1} conversationTokenUsage={conversationTokenUsage} compact={false} {...callbacks} />);

    expect(view.container.querySelector(".collapsed-content")).toBe(collapsed);
    expect(view.container.querySelector(".expanded-content")).toBe(expanded);
    expect(view.container.querySelector(".quota-card--compact")).toBeNull();
  });

  it("uses a semantic account chip without starting a window drag", () => {
    const onAccount = vi.fn();
    const onDrag = vi.fn();
    const view = render(<QuotaCard
      snapshot={snapshot}
      preferences={preferences}
      providerCount={1}
      onPrevious={vi.fn()}
      onNext={vi.fn()}
      onTogglePin={vi.fn()}
      onLock={vi.fn()}
      onLanguage={vi.fn()}
      onDrag={onDrag}
      onHover={vi.fn()}
      accountAlias="个人号"
      onAccount={onAccount}
    />);
    const button = view.getByRole("button", { name: "个人号 · PLUS" });
    fireEvent.mouseDown(button, { button: 0 });
    fireEvent.click(button);
    expect(onAccount).toHaveBeenCalledTimes(1);
    expect(onDrag).not.toHaveBeenCalled();
  });

  it("shows the five-hour and weekly quotas together when both windows exist", () => {
    const view = render(<QuotaCard snapshot={snapshot} preferences={preferences} providerCount={1} {...callbacks} />);
    const card = view.container.querySelector(".quota-card");
    const progress = view.getByRole("progressbar", { name: "5 小时额度剩余 72%" });

    expect(card?.classList.contains("quota-card--dual-quota")).toBe(true);
    expect(card?.classList.contains("quota-card--weekly-only")).toBe(false);
    expect(view.getByText("5 小时剩余")).not.toBeNull();
    expect(view.getByText(/^本周剩余/)).not.toBeNull();
    expect(progress.getAttribute("aria-valuenow")).toBe("72");
    expect(view.getByText("84")).not.toBeNull();
  });

  it("uses the weekly quota as the only quota for accounts without a five-hour window", () => {
    const weeklyOnlySnapshot: ProviderSnapshot = {
      ...snapshot,
      plan: "PRO",
      shortWindow: null,
      weeklyWindow: { remainingPercent: 86, resetsAt: null, windowSeconds: 604_800 },
    };
    const view = render(<QuotaCard snapshot={weeklyOnlySnapshot} preferences={preferences} providerCount={1} {...callbacks} />);
    const card = view.container.querySelector(".quota-card");
    const progress = view.getByRole("progressbar", { name: "本周额度剩余 86%" });

    expect(card?.classList.contains("quota-card--weekly-only")).toBe(true);
    expect(card?.classList.contains("quota-card--dual-quota")).toBe(false);
    expect(view.getByText("本周剩余")).not.toBeNull();
    expect(view.queryByText("5 小时剩余")).toBeNull();
    expect(progress.getAttribute("aria-valuenow")).toBe("86");
    expect(view.queryByText(/^本周剩余 · 至/)).toBeNull();
  });

  it("renders the top dual-icon switcher without legacy up/down arrows and blocks drag propagation", () => {
    const onSelectProvider = vi.fn();
    const onDrag = vi.fn();
    const view = render(
      <QuotaCard
        snapshot={snapshot}
        preferences={preferences}
        providerCount={2}
        activeProvider="codex"
        onSelectProvider={onSelectProvider}
        {...callbacks}
        onDrag={onDrag}
      />,
    );

    expect(view.queryByRole("button", { name: "上一个服务" })).toBeNull();
    expect(view.queryByRole("button", { name: "下一个服务" })).toBeNull();

    const codexBtn = view.getByRole("button", { name: "切换到 Codex" });
    const agyBtn = view.getByRole("button", { name: "切换到反重力" });
    expect(codexBtn.getAttribute("aria-pressed")).toBe("true");
    expect(agyBtn.getAttribute("aria-pressed")).toBe("false");

    fireEvent.mouseDown(agyBtn, { button: 0 });
    fireEvent.click(agyBtn);
    expect(onSelectProvider).toHaveBeenCalledWith("antigravity");
    expect(onDrag).not.toHaveBeenCalled();
  });

  it("renders Antigravity model pools without Codex token stats or account picker", () => {
    const agySnapshot: ProviderSnapshot = {
      provider: "antigravity",
      displayName: "ANTIGRAVITY",
      plan: "AI",
      shortWindow: { remainingPercent: 75, resetsAt: null, windowSeconds: 18_000 },
      weeklyWindow: { remainingPercent: 87, resetsAt: null, windowSeconds: 604_800 },
      resetCredits: null,
      modelPools: [
        {
          id: "gemini-models",
          name: "Gemini Models",
          shortWindow: { remainingPercent: 90, resetsAt: "2026-12-25T09:05:17Z", windowSeconds: 18_000 },
          weeklyWindow: { remainingPercent: 97, resetsAt: "2026-12-27T01:23:00Z", windowSeconds: 604_800 },
        },
        {
          id: "claude-and-gpt-models",
          name: "Claude and GPT models",
          shortWindow: { remainingPercent: 75, resetsAt: "2026-12-25T09:24:29Z", windowSeconds: 18_000 },
          weeklyWindow: { remainingPercent: 87, resetsAt: "2027-01-01T04:24:29Z", windowSeconds: 604_800 },
        },
      ],
      updatedAt: "2026-12-25T05:00:00Z",
      status: "ok",
      message: null,
    };

    const view = render(
      <QuotaCard
        snapshot={agySnapshot}
        preferences={preferences}
        providerCount={2}
        activeProvider="antigravity"
        onSelectProvider={vi.fn()}
        {...callbacks}
      />,
    );

    expect(view.getByText("Gemini 5h")).not.toBeNull();
    expect(view.queryByText("5 小时最低剩余")).toBeNull();
    expect(view.queryByText("本周最低")).toBeNull();
    expect(view.getByText("Claude 5h")).not.toBeNull();
    expect(view.getByText("Gemini 周剩余")).not.toBeNull();
    expect(view.getByText("Claude 周剩余")).not.toBeNull();
    expect(view.getByText("Gemini")).not.toBeNull();
    expect(view.getByText("Claude / GPT")).not.toBeNull();
    expect(view.getByText("周 12/27 重置")).not.toBeNull();
    expect(view.getByText("周 1/1 重置")).not.toBeNull();
    expect(view.queryByText("当前窗口使用量")).toBeNull();
    expect(view.queryByText(/重置机会/)).toBeNull();
    expect(view.queryByRole("button", { name: /ANTIGRAVITY/i })).toBeNull();
  });

  it("uses compact English labels in Antigravity view so numeric columns do not shift", () => {
    const agySnapshot: ProviderSnapshot = {
      provider: "antigravity",
      displayName: "ANTIGRAVITY",
      plan: "AI",
      shortWindow: { remainingPercent: 29, resetsAt: null, windowSeconds: 18_000 },
      weeklyWindow: { remainingPercent: 78, resetsAt: null, windowSeconds: 604_800 },
      resetCredits: null,
      modelPools: [
        {
          id: "gemini-models",
          name: "Gemini Models",
          shortWindow: { remainingPercent: 29, resetsAt: "2026-12-25T09:05:17Z", windowSeconds: 18_000 },
          weeklyWindow: { remainingPercent: 78, resetsAt: "2026-12-27T01:23:00Z", windowSeconds: 604_800 },
        },
        {
          id: "claude-and-gpt-models",
          name: "Claude and GPT models",
          shortWindow: { remainingPercent: 75, resetsAt: "2026-12-25T09:24:29Z", windowSeconds: 18_000 },
          weeklyWindow: { remainingPercent: 87, resetsAt: "2027-01-01T04:24:29Z", windowSeconds: 604_800 },
        },
      ],
      updatedAt: "2026-12-25T05:00:00Z",
      status: "ok",
      message: null,
    };

    const view = render(
      <QuotaCard
        snapshot={agySnapshot}
        preferences={{ ...preferences, language: "en" }}
        providerCount={2}
        activeProvider="antigravity"
        onSelectProvider={vi.fn()}
        {...callbacks}
      />,
    );

    expect(view.getByText("Gemini 5h")).not.toBeNull();
    expect(view.getByText("Claude 5h")).not.toBeNull();
    expect(view.getByText("Gemini weekly")).not.toBeNull();
    expect(view.getByText("Claude weekly")).not.toBeNull();
  });

  it("renders the matching provider icon inside the bottom-right preview button", () => {
    const onPalettePreview = vi.fn();
    const onDrag = vi.fn();
    const codexView = render(
      <QuotaCard
        snapshot={snapshot}
        preferences={preferences}
        providerCount={2}
        activeProvider="codex"
        onSelectProvider={vi.fn()}
        onPalettePreview={onPalettePreview}
        {...callbacks}
        onDrag={onDrag}
      />,
    );

    const codexMark = codexView.getByRole("button", { name: "打开色彩预览" });
    expect(codexMark.classList.contains("provider-mark--antigravity")).toBe(false);
    expect(codexMark.querySelector("img")).not.toBeNull();
    expect(codexMark.querySelector("svg")).toBeNull();
    codexView.unmount();

    const agySnapshot: ProviderSnapshot = {
      provider: "antigravity",
      displayName: "ANTIGRAVITY",
      plan: "AI",
      shortWindow: { remainingPercent: 75, resetsAt: null, windowSeconds: 18_000 },
      weeklyWindow: { remainingPercent: 87, resetsAt: null, windowSeconds: 604_800 },
      resetCredits: null,
      modelPools: [
        {
          id: "gemini-models",
          name: "Gemini Models",
          shortWindow: { remainingPercent: 75, resetsAt: "2026-12-25T09:05:17Z", windowSeconds: 18_000 },
          weeklyWindow: { remainingPercent: 87, resetsAt: "2026-12-27T01:23:00Z", windowSeconds: 604_800 },
        },
      ],
      updatedAt: "2026-12-25T05:00:00Z",
      status: "ok",
      message: null,
    };

    const agyView = render(
      <QuotaCard
        snapshot={agySnapshot}
        preferences={preferences}
        providerCount={2}
        activeProvider="antigravity"
        onSelectProvider={vi.fn()}
        onPalettePreview={onPalettePreview}
        palettePreviewActive={false}
        {...callbacks}
        onDrag={onDrag}
      />,
    );

    const agyMark = agyView.getByRole("button", { name: "打开色彩预览" });
    const agySvg = agyMark.querySelector("svg");
    expect(agyMark.classList.contains("provider-mark--antigravity")).toBe(true);
    expect(agyMark.getAttribute("aria-pressed")).toBe("false");
    expect(agyMark.querySelector("img")).toBeNull();
    expect(agySvg?.getAttribute("viewBox")).toBe("0 0 24 24");
    expect(agySvg?.classList.contains("provider-switcher__icon--antigravity")).toBe(false);

    fireEvent.mouseDown(agyMark, { button: 0 });
    fireEvent.click(agyMark);
    expect(onPalettePreview).toHaveBeenCalledTimes(1);
    expect(onDrag).not.toHaveBeenCalled();

    agyView.rerender(
      <QuotaCard
        snapshot={agySnapshot}
        preferences={preferences}
        providerCount={2}
        activeProvider="antigravity"
        onSelectProvider={vi.fn()}
        onPalettePreview={onPalettePreview}
        palettePreviewActive
        {...callbacks}
        onDrag={onDrag}
      />,
    );
    const activeMark = agyView.getByRole("button", { name: "退出色彩预览" });
    expect(activeMark.getAttribute("aria-pressed")).toBe("true");
    expect(activeMark.classList.contains("provider-mark--antigravity")).toBe(true);
  });
});
