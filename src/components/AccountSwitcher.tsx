import { Check, PencilSimple, Plus, Trash } from "@phosphor-icons/react";
import { useEffect, useMemo, useRef, useState } from "react";
import {
  accountCopy,
  beginAccountLogin,
  cancelAccountLogin,
  deleteAccount,
  getAccountVault,
  getAccountWeeklyQuotas,
  listenAccountEvents,
  pollAccountLogin,
  renameAccount,
  saveCurrentAccount,
  switchAccount,
  type AccountLoginStatus,
  type AccountWindowTheme,
  type AccountWeeklyQuota,
  type AccountVault,
} from "../lib/accounts";
import { getPreferences, setAccountSwitcherExpanded } from "../lib/bridge";
import { normalizeLanguage } from "../lib/i18n";
import { quotaThemeStyle } from "../lib/quotaTheme";
import type { Language } from "../types";

export function AccountSwitcher() {
  const [language, setLanguage] = useState<Language>("zh-CN");
  const [vault, setVault] = useState<AccountVault | null>(null);
  const [alias, setAlias] = useState("");
  const [login, setLogin] = useState<AccountLoginStatus | null>(null);
  const [busyId, setBusyId] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [addFormOpen, setAddFormOpen] = useState(false);
  const [weeklyQuotas, setWeeklyQuotas] = useState<Map<string, AccountWeeklyQuota>>(() => new Map());
  const [windowTheme, setWindowTheme] = useState<AccountWindowTheme | null>(null);
  const [action, setAction] = useState<{ kind: "delete" | "rename"; id: string; name: string } | null>(null);
  const [draft, setDraft] = useState("");
  const dialogRef = useRef<HTMLDialogElement>(null);
  const aliasInputRef = useRef<HTMLInputElement>(null);
  const refreshWeeklyQuotasRef = useRef<(() => Promise<void>) | null>(null);
  const t = useMemo(() => accountCopy(language), [language]);

  useEffect(() => {
    let disposed = false;
    void getPreferences().then((preferences) => setLanguage(normalizeLanguage(preferences.language))).catch(() => undefined);
    void getAccountVault().then(setVault).catch((error) => setNotice(String(error)));
    let cleanup = () => {};
    void listenAccountEvents({
      onVault: setVault,
      onSwitched: () => setNotice(t.switched),
      onOpened: (theme) => { setNotice(null); setAction(null); setWindowTheme(theme); setAddFormOpen(false); setAlias(""); },
      onThemeChanged: setWindowTheme,
      onError: setNotice,
      onSnapshotsUpdated: () => { void refreshWeeklyQuotasRef.current?.(); },
    }).then((value) => { if (disposed) value(); else cleanup = value; });
    return () => { disposed = true; cleanup(); };
  }, [t.switched]);

  useEffect(() => {
    if (notice !== t.switched) return;
    const timer = window.setTimeout(() => {
      setNotice((current) => current === t.switched ? null : current);
    }, 10_000);
    return () => window.clearTimeout(timer);
  }, [notice, t.switched]);

  useEffect(() => {
    let disposed = false;
    let inFlight = false;
    const refreshWeeklyQuotas = async () => {
      if (inFlight) return;
      inFlight = true;
      try {
        const values = await getAccountWeeklyQuotas();
        if (!disposed) setWeeklyQuotas(new Map(values.map((value) => [value.profileId, value])));
      } catch {
        // Preserve the last successful values; account operations remain independently usable.
      } finally {
        inFlight = false;
      }
    };
    refreshWeeklyQuotasRef.current = refreshWeeklyQuotas;
    void refreshWeeklyQuotas();
    const timer = window.setInterval(() => void refreshWeeklyQuotas(), 10_000);
    return () => { disposed = true; refreshWeeklyQuotasRef.current = null; window.clearInterval(timer); };
  }, [vault?.activeProfileId]);

  useEffect(() => {
    if (!login || login.status !== "running") return;
    const timer = window.setInterval(() => {
      void pollAccountLogin(login.taskId).then((status) => {
        setLogin(status);
        if (status.status === "completed") {
          setAlias("");
          setAddFormOpen(false);
          void getAccountVault().then(setVault);
        } else if (status.status === "failed") {
          setNotice(status.message);
        }
      }).catch((error) => setNotice(String(error)));
    }, 800);
    return () => window.clearInterval(timer);
  }, [login]);

  useEffect(() => {
    const dialog = dialogRef.current;
    if (!dialog || !action) return;
    if (!vault?.profiles.some((p) => p.id === action.id && p.alias === action.name)) {
      setAction(null);
      return;
    }
    if (!dialog.open) dialog.showModal();
    dialog.querySelector<HTMLElement>("input, button")?.focus();
  }, [action, vault]);

  const run = async (profileId: string, operation: () => Promise<AccountVault>) => {
    setBusyId(profileId);
    setNotice(null);
    try { setVault(await operation()); } catch (error) { setNotice(String(error)); } finally { setBusyId(null); }
  };

  const handleSwitch = async (id: string) => {
    setBusyId(id);
    setNotice(null);
    try {
      const current = await getAccountVault();
      setVault(current);
      if (current.activeProfileId === id) return;
      if (current.hasCurrentLogin && !current.currentLoginSaved) {
        setAddFormOpen(true);
        aliasInputRef.current?.focus();
        return;
      }
      await switchAccount(id);
      setVault(await getAccountVault());
    } catch (error) {
      setNotice(String(error));
      void getAccountVault().then(setVault).catch(() => undefined);
    } finally { setBusyId(null); }
  };

  const handleSaveCurrent = async () => {
    setBusyId("save-current");
    setNotice(null);
    try { setVault(await saveCurrentAccount(alias)); setAlias(""); setAddFormOpen(false); } catch (error) { setNotice(String(error)); } finally { setBusyId(null); }
  };

  const handleAdd = async (replaceProfileId: string | null = null, nextAlias = alias) => {
    setNotice(null);
    try { setLogin(await beginAccountLogin(nextAlias, replaceProfileId)); } catch (error) { setNotice(String(error)); }
  };

  const handleCancel = async () => {
    if (!login) return;
    await cancelAccountLogin(login.taskId).catch((error) => setNotice(String(error)));
    setLogin(null);
  };

  const toggleAddForm = () => {
    if (login?.status === "running") return;
    if (addFormOpen) setAlias("");
    setAddFormOpen((open) => !open);
  };

  const addFormVisible = addFormOpen || login?.status === "running";
  const noticeText = language === "zh-CN" && notice ? ({
    "This account is already active.": "当前已在使用此账号。",
    "Save the current Codex account before switching.": "当前账号尚未保存，请点击＋保存后再切换。",
    "Codex login changed. Please retry.": "登录信息刚刚更新，请重新选择账号。",
    "The only recoverable current account cannot be deleted.": "这是唯一可恢复的当前账号，无法删除。",
  } as Record<string, string>)[notice] ?? notice : notice;
  const noticeVisible = login?.status === "running" || notice !== null;

  useEffect(() => {
    const reducedMotion = window.matchMedia?.("(prefers-reduced-motion: reduce)").matches ?? false;
    void setAccountSwitcherExpanded(addFormVisible, reducedMotion, noticeVisible).catch((error) => setNotice(String(error)));
    if (addFormVisible) aliasInputRef.current?.focus();
  }, [addFormVisible, noticeVisible]);

  return (
    <main
      className={`account-switcher${addFormVisible ? " account-switcher--expanded" : ""}${windowTheme?.percent == null ? " account-switcher--neutral" : ""}`}
      style={windowTheme?.percent == null ? undefined : quotaThemeStyle(windowTheme.percent, windowTheme.colors)}
      aria-label={t.title}
    >
      <header className="account-switcher__header">
        <div><h1>{t.title}</h1><p>{t.localTokens}</p></div>
        <button type="button" onClick={toggleAddForm} disabled={login?.status === "running"} aria-label={t.add} title={t.add} aria-expanded={addFormVisible} aria-controls="account-add-form"><Plus /></button>
      </header>

      <section className="account-switcher__body" aria-live="polite">
        {!vault ? <p className="account-empty">…</p> : null}
        {vault && !vault.currentLoginSaved ? <p className="account-empty">{vault.hasCurrentLogin ? t.empty : t.missing}</p> : null}
        {vault?.profiles.map((profile) => {
          const quota = weeklyQuotas.get(profile.id);
          const needsLogin = !profile.isActive && (profile.credentialStatus === "invalid" || quota?.status === "signed_out");
          return (
          <article className={`account-row${profile.isActive ? " account-row--active" : ""}`} key={profile.id}>
            <span className="account-row__status" aria-hidden="true">{profile.isActive ? <Check /> : null}</span>
            <div className="account-row__identity"><strong>{profile.alias}</strong><small>{profile.maskedEmail ?? "—"}</small><span className="account-row__quota" title={quota?.message ?? undefined}>{(() => {
              if (needsLogin) return t.quotaExpired;
              if (quota?.remainingPercent != null) return `${t.weekly} ${Math.round(quota.remainingPercent)}%`;
              return t.quotaUnavailable;
            })()}</span></div>
            <span className="account-row__label">{profile.isActive ? t.current : ""}</span>
            {!profile.isActive && !needsLogin ? <button type="button" disabled={busyId !== null} onClick={() => void handleSwitch(profile.id)}>{t.switch}</button> : null}
            {needsLogin ? <button type="button" disabled={login?.status === "running"} onClick={() => void handleAdd(profile.id, profile.alias)}>{t.invalid}</button> : null}
            <button type="button" className="account-icon-button account-icon-button--rename" disabled={busyId !== null} aria-label={`${t.rename} ${profile.alias}`} title={t.rename} onClick={() => { setDraft(profile.alias); setAction({ kind: "rename", id: profile.id, name: profile.alias }); }}><PencilSimple /></button>
            <button type="button" className="account-icon-button account-icon-button--delete account-icon-button--danger" disabled={busyId !== null} aria-label={`${t.remove} ${profile.alias}`} title={t.remove} onClick={() => setAction({ kind: "delete", id: profile.id, name: profile.alias })}><Trash /></button>
          </article>
          );
        })}
      </section>

      <div className={`account-switcher__form-shell${addFormVisible ? " account-switcher__form-shell--open" : ""}`} aria-hidden={!addFormVisible} inert={!addFormVisible}>
        <footer className="account-switcher__footer" id="account-add-form">
          <label><span>{t.alias}</span><input ref={aliasInputRef} value={alias} maxLength={32} disabled={!addFormVisible} onChange={(event) => setAlias(event.target.value)} /></label>
          {login?.status === "running" ? (
            <button type="button" className="account-secondary" onClick={() => void handleCancel()}>{t.cancel}</button>
          ) : vault?.hasCurrentLogin && !vault.currentLoginSaved ? (
            <button type="button" disabled={!alias.trim() || busyId !== null} onClick={() => void handleSaveCurrent()}>{t.saveCurrent}</button>
          ) : (
            <button type="button" disabled={!alias.trim()} onClick={() => void handleAdd()}><Plus />{t.add}</button>
          )}
        </footer>
      </div>
      {login?.status === "running" ? <p className="account-notice" role="status">{t.browser}</p> : notice ? <p className="account-notice" role="status" title={noticeText ?? undefined}>{noticeText}</p> : null}
      {action && (
        <dialog ref={dialogRef} className="account-dialog" aria-labelledby="account-action-title"
          aria-describedby="account-action-name" onCancel={() => setAction(null)}>
          <form onSubmit={(event) => {
            event.preventDefault();
            if (busyId || (action.kind === "rename" && !draft.trim())) return;
            setAction(null);
            void run(action.id, () => action.kind === "delete"
              ? deleteAccount(action.id) : renameAccount(action.id, draft.trim()));
          }}>
            <h2 id="account-action-title">{action.kind === "delete" ? t.confirmDelete : t.rename}</h2>
            <p id="account-action-name">{action.name}</p>
            {action.kind === "rename" && <input aria-label={t.alias} maxLength={32} value={draft}
              onChange={(event) => setDraft(event.target.value)} />}
            <div>
              <button type="button" onClick={() => setAction(null)}>{t.dismiss}</button>
              <button type="submit" className={action.kind === "delete" ? "danger" : ""}
                disabled={busyId !== null || (action.kind === "rename" && !draft.trim())}>
                {action.kind === "delete" ? t.remove : t.rename}
              </button>
            </div>
          </form>
        </dialog>
      )}
    </main>
  );
}
