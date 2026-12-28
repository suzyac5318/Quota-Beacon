import { memo } from "react";
import codexLogo from "../../codex.svg";
import type { ProviderId } from "../types";
import { AntigravityIcon } from "./ProviderSwitcher";

export const ProviderMark = memo(function ProviderMark({
  provider = "codex",
  active = false,
  onClick,
}: {
  provider?: ProviderId;
  active?: boolean;
  onClick?: () => void;
}) {
  const isAntigravity = provider === "antigravity";
  return (
    <button
      type="button"
      className={`provider-mark${isAntigravity ? " provider-mark--antigravity" : ""}${active ? " provider-mark--active" : ""}`}
      aria-label={active ? "退出色彩预览" : "打开色彩预览"}
      aria-pressed={active}
      onMouseDown={(event) => event.stopPropagation()}
      onClick={onClick}
    >
      {isAntigravity ? <AntigravityIcon className="provider-mark__icon--antigravity" /> : <img src={codexLogo} alt="" />}
    </button>
  );
});
