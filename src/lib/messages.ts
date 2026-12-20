import type { SwitchError } from "./backend";

export const switchErrorMessages: Record<SwitchError, string> = {
  monitorNotFound: "対応しているモニターが見つかりません。つないでいるか確かめてください",
  sharedShortcut:
    "つながっている複数のモニターで、同じショートカットを使っています。設定で変えてください",
  sameModelTwice: "同じ機種が2台つながっているため、切り替えられません",
  sendFailed: "切り替えの命令を送れませんでした",
  unsupported: "この PC からの切り替えには、まだ対応していません",
};

/** 命令を頼んだときの失敗。知らない失敗も、送れていないことに変わりはない */
export function toSwitchError(error: unknown): SwitchError {
  return typeof error === "string" && Object.hasOwn(switchErrorMessages, error)
    ? (error as SwitchError)
    : "sendFailed";
}
