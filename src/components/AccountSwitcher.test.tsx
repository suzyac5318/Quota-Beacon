// @vitest-environment jsdom

import { act, cleanup, fireEvent, render, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { AccountSwitcher } from "./AccountSwitcher";

const mocks = vi.hoisted(() => ({
  switchAccount: vi.fn(),
  remove: vi.fn(), rename: vi.fn(),
  saveCurrentAccount: vi.fn(),
  getAccountVault: vi.fn(),
  getAccountWeeklyQuotas: vi.fn(),
  setAccountSwitcherExpanded: vi.fn(async () => undefined),
  accountHandlers: null as null | {
    onOpened?: (theme: { percent: number | null; colors: string[] }) => void;
    onThemeChanged?: (theme: { percent: number | null; colors: string[] }) => void;
    onSwitched?: () => void;
  },
}));

vi.mock("../lib/accounts", () => ({
  accountCopy: () => ({
    dismiss: "取消", confirmDelete: "删除已保存的账号？", title: "Codex 账号", close: "关闭", saveCurrent: "保存当前账号", alias: "账号名称",
    add: "添加账号", cancel: "取消登录", current: "当前使用", switch: "切换", rename: "重命名", remove: "删除",
    empty: "请先显式保存当前 Codex 登录，再添加其他账号。", browser: "请在浏览器中完成官方 Codex 登录。",
    switched: "凭据已切换；重启 Codex 后完整生效。", invalid: "重新登录", restart: "切换并重启", restartConfirm: "重启确认", localTokens: "Token 统计继续显示本机全部 Codex 会话累计。",
    weekly: "周", quotaUnavailable: "周 --", quotaExpired: "重新登录",
  }),
  beginAccountLogin: vi.fn(), cancelAccountLogin: vi.fn(), closeAccountSwitcher: vi.fn(), deleteAccount: mocks.remove,
  getAccountVault: mocks.getAccountVault,
  getAccountWeeklyQuotas: mocks.getAccountWeeklyQuotas,
  listenAccountEvents: vi.fn(async (handlers: {
    onOpened?: (theme: { percent: number | null; colors: string[] }) => void;
    onThemeChanged?: (theme: { percent: number | null; colors: string[] }) => void;
    onSwitched?: () => void;
  }) => { mocks.accountHandlers = handlers; return () => {}; }), pollAccountLogin: vi.fn(), renameAccount: mocks.rename,
  saveCurrentAccount: mocks.saveCurrentAccount.mockResolvedValue({
    profiles: [{ id: "personal", alias: "个人号", maskedEmail: "p***@example.com", isActive: true, credentialStatus: "ready" }],
    activeProfileId: "personal", hasCurrentLogin: true, currentLoginSaved: true,
  }),
  switchAccount: mocks.switchAccount,
}));

vi.mock("../lib/bridge", () => ({
  getPreferences: vi.fn(async () => ({ language: "zh-CN" })),
  setAccountSwitcherExpanded: mocks.setAccountSwitcherExpanded,
}));

describe("AccountSwitcher", () => {
  beforeEach(() => {
    cleanup();
    mocks.accountHandlers = null;
    mocks.saveCurrentAccount.mockClear();
    mocks.getAccountVault.mockReset().mockResolvedValue({ profiles: [], activeProfileId: null, hasCurrentLogin: true, currentLoginSaved: false });
    mocks.getAccountWeeklyQuotas.mockReset().mockResolvedValue([]);
    mocks.setAccountSwitcherExpanded.mockClear();
  });

  it("keeps deletion and renaming in the window and requires confirmation", async () => {
    HTMLDialogElement.prototype.showModal = function () { this.open = true; };
    const profile = { id: "one", alias: "测试号", isActive: false, credentialStatus: "ready" };
    const vault = { profiles: [profile], currentLoginSaved: true };
    mocks.getAccountVault.mockResolvedValue(vault);
    mocks.rename.mockResolvedValue(vault);
    mocks.remove.mockResolvedValue({ ...vault, profiles: [] });
    const view = render(<AccountSwitcher />);
    fireEvent.click(await view.findByLabelText("删除 测试号"));
    fireEvent.click(view.getByText("取消"));
    expect(mocks.remove).not.toHaveBeenCalled();
    fireEvent.click(view.getByLabelText("重命名 测试号"));
    const input = view.getByRole("textbox");
    fireEvent.change(input, { target: { value: " " } });
    expect((view.getByRole("button", { name: "重命名" }) as HTMLButtonElement).disabled).toBe(true);
    fireEvent.change(input, { target: { value: " 新名称 " } });
    await act(async () => fireEvent.click(view.getByRole("button", { name: "重命名" })));
    expect(mocks.rename).toHaveBeenCalledWith("one", "新名称");
    fireEvent.click(view.getByLabelText("删除 测试号"));
    await act(async () => fireEvent.click(view.getByRole("button", { name: "删除" })));
    expect(mocks.remove).toHaveBeenCalledWith("one");
    expect(view.queryByText("测试号")).toBeNull();
  });

  it("rechecks an externally changed login before switching and offers to save it", async () => {
    const profile = { id: "one", alias: "已保存", isActive: false, credentialStatus: "ready" };
    const vault = { profiles: [profile], hasCurrentLogin: true, currentLoginSaved: true };
    mocks.getAccountVault.mockResolvedValue(vault);
    const view = render(<AccountSwitcher />);
    const button = await view.findByRole("button", { name: "切换" });
    mocks.getAccountVault.mockResolvedValue({ ...vault, currentLoginSaved: false });
    await act(async () => fireEvent.click(button));
    expect(mocks.switchAccount).not.toHaveBeenCalled();
    expect(view.getByRole("button", { name: "添加账号" }).getAttribute("aria-expanded")).toBe("true");
    expect(document.activeElement).toBe(view.getByLabelText("账号名称"));
  });

  it("requires an explicit user action before saving the current login", async () => {
    const view = render(<AccountSwitcher />);
    await waitFor(() => expect(view.getByText("请先显式保存当前 Codex 登录，再添加其他账号。")).not.toBeNull());
    expect(mocks.saveCurrentAccount).not.toHaveBeenCalled();
    const formShell = view.container.querySelector(".account-switcher__form-shell");
    const aliasInput = view.getByLabelText("账号名称") as HTMLInputElement;
    expect(formShell?.getAttribute("aria-hidden")).toBe("true");
    expect(aliasInput.disabled).toBe(true);
    const addButton = view.getByRole("button", { name: "添加账号" });
    expect(addButton.getAttribute("aria-expanded")).toBe("false");
    fireEvent.click(addButton);
    expect(addButton.getAttribute("aria-expanded")).toBe("true");
    expect(formShell?.getAttribute("aria-hidden")).toBe("false");
    expect(aliasInput.disabled).toBe(false);
    expect(document.activeElement).toBe(aliasInput);
    fireEvent.change(aliasInput, { target: { value: "未提交" } });
    fireEvent.click(addButton);
    expect(addButton.getAttribute("aria-expanded")).toBe("false");
    expect(formShell?.getAttribute("aria-hidden")).toBe("true");
    expect(aliasInput.disabled).toBe(true);
    expect(aliasInput.value).toBe("");
    fireEvent.click(addButton);
    fireEvent.change(aliasInput, { target: { value: "个人号" } });
    fireEvent.click(view.getByRole("button", { name: "保存当前账号" }));
    await waitFor(() => expect(mocks.saveCurrentAccount).toHaveBeenCalledWith("个人号"));
    expect(view.getByText("p***@example.com")).not.toBeNull();
  });

  it("resets the add form whenever the account window is reopened", async () => {
    const view = render(<AccountSwitcher />);
    await waitFor(() => expect(mocks.accountHandlers).not.toBeNull());
    const addButton = view.getByRole("button", { name: "添加账号" });
    fireEvent.click(addButton);
    const aliasInput = view.getByLabelText("账号名称") as HTMLInputElement;
    fireEvent.change(aliasInput, { target: { value: "未提交" } });
    act(() => mocks.accountHandlers?.onOpened?.({ percent: 60, colors: ["#eb5b58", "#f1a06f", "#f5d98f", "#e3f4b8", "#b9e4c9"] }));
    expect(addButton.getAttribute("aria-expanded")).toBe("false");
    expect(view.container.querySelector(".account-switcher__form-shell")?.getAttribute("aria-hidden")).toBe("true");
    expect(aliasInput.disabled).toBe(true);
    expect(aliasInput.value).toBe("");
  });

  it("uses the active five-hour quota theme and preserves neutral fallback", async () => {
    const view = render(<AccountSwitcher />);
    await waitFor(() => expect(mocks.accountHandlers).not.toBeNull());
    const shell = view.container.querySelector(".account-switcher") as HTMLElement;
    expect(shell.classList.contains("account-switcher--neutral")).toBe(true);

    act(() => mocks.accountHandlers?.onOpened?.({
      percent: 60,
      colors: ["#eb5b58", "#f1a06f", "#f5d98f", "#e3f4b8", "#b9e4c9"],
    }));
    expect(shell.classList.contains("account-switcher--neutral")).toBe(false);
    expect(shell.style.getPropertyValue("--card-base")).toBe("#e3f4b8");
    expect(shell.style.getPropertyValue("--glass-control-tint")).toContain("16%");

    act(() => mocks.accountHandlers?.onThemeChanged?.({ percent: null, colors: [] }));
    expect(shell.classList.contains("account-switcher--neutral")).toBe(true);
    expect(shell.style.getPropertyValue("--card-base")).toBe("");
  });

  it("dismisses the switch notice after ten seconds without showing a restart button", async () => {
    mocks.getAccountVault.mockResolvedValue({
      profiles: [
        { id: "personal", alias: "个人号", maskedEmail: "p***@example.com", isActive: true, credentialStatus: "ready" },
        { id: "work", alias: "工作号", maskedEmail: "w***@example.com", isActive: false, credentialStatus: "ready" },
      ],
      activeProfileId: "personal", hasCurrentLogin: true, currentLoginSaved: true,
    });
    const view = render(<AccountSwitcher />);
    await waitFor(() => expect(view.getByRole("button", { name: "切换" })).not.toBeNull());
    expect(view.queryByRole("button", { name: "切换并重启" })).toBeNull();
    const timeoutSpy = vi.spyOn(window, "setTimeout");

    act(() => mocks.accountHandlers?.onSwitched?.());

    await waitFor(() => expect(view.getByRole("status").textContent).toContain("重启 Codex 后完整生效"));
    await waitFor(() => expect(mocks.setAccountSwitcherExpanded).toHaveBeenLastCalledWith(false, false, true));
    const dismissCall = timeoutSpy.mock.calls.find(([, delay]) => delay === 10_000);
    expect(dismissCall).toBeDefined();
    act(() => (dismissCall?.[0] as () => void)());
    expect(view.queryByText(/重启 Codex 后完整生效/)).toBeNull();
    await waitFor(() => expect(mocks.setAccountSwitcherExpanded).toHaveBeenLastCalledWith(false, false, false));
    timeoutSpy.mockRestore();
  });

  it("does not request another login for the current account based on an old saved credential", async () => {
    mocks.getAccountVault.mockResolvedValue({
      profiles: [{ id: "one", alias: "已登录", isActive: true, credentialStatus: "invalid" }],
      activeProfileId: "one", hasCurrentLogin: true, currentLoginSaved: true,
    });
    mocks.getAccountWeeklyQuotas.mockResolvedValue([{ profileId: "one", remainingPercent: 62, status: "ok" }]);
    const view = render(<AccountSwitcher />);
    expect(await view.findByText("周 62%")).not.toBeNull();
    expect(view.queryByText("重新登录")).toBeNull();
  });

  it("shows only the rounded weekly quota for each saved account", async () => {
    mocks.getAccountVault.mockResolvedValue({
      profiles: [
        { id: "personal", alias: "个人号", maskedEmail: "p***@example.com", isActive: true, credentialStatus: "ready" },
        { id: "work", alias: "工作号", maskedEmail: "w***@example.com", isActive: false, credentialStatus: "ready" },
      ],
      activeProfileId: "personal", hasCurrentLogin: true, currentLoginSaved: true,
    });
    mocks.getAccountWeeklyQuotas.mockResolvedValue([
      { profileId: "personal", remainingPercent: 64.6, status: "ok", message: null },
      { profileId: "work", remainingPercent: 31.2, status: "ok", message: null },
    ]);

    const view = render(<AccountSwitcher />);

    await waitFor(() => expect(view.getByText("周 65%")).not.toBeNull());
    expect(view.getByText("周 31%")).not.toBeNull();
    expect(view.queryByText(/5\s*小时/)).toBeNull();
    expect(view.queryByText(/分钟前|已过期/)).toBeNull();
  });
});
