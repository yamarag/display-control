import type { ShortcutError, SwitchError } from "./backend";
import type { Platform } from "./platform";

export const switchErrorMessages: Record<SwitchError, string> = {
  monitorNotFound: "対応しているモニターが見つかりません。つないでいるか確かめてください",
  sharedShortcut:
    "つながっている複数のモニターで、同じショートカットを使っています。設定で変えてください",
  sameModelTwice: "同じ機種が2台つながっているため、切り替えられません",
  sendFailed: "切り替えの命令を送れませんでした",
  notOnNvidia:
    "このつなぎ方では切り替えられません。NVIDIA のグラフィックスボードの端子につないでください",
  unsupported: "この PC からの切り替えには、まだ対応していません",
};

/** 命令を頼んだときの失敗。知らない失敗も、送れていないことに変わりはない */
export function toSwitchError(error: unknown): SwitchError {
  return typeof error === "string" && Object.hasOwn(switchErrorMessages, error)
    ? (error as SwitchError)
    : "sendFailed";
}

const shortcutErrorMessages: Record<Exclude<ShortcutError, "needsModifier">, string> = {
  duplicate: "このモニターのほかの入力で使っています",
  inUse: "登録できません。ほかのアプリが使っているか、使えないキーです",
  invalid: "この組み合わせは使えません",
  saveFailed: "設定を保存できませんでした",
};

const needsModifierMessages: Record<Platform, string> = {
  mac: "Control・Option・Command のどれかと組み合わせてください",
  windows: "Ctrl・Alt・Win のどれかと組み合わせてください",
};

export function shortcutErrorMessage(error: ShortcutError, platform: Platform): string {
  return error === "needsModifier" ? needsModifierMessages[platform] : shortcutErrorMessages[error];
}

/** ショートカットを変えたときの失敗。知らない失敗も、残っていないことに変わりはない */
export function toShortcutError(error: unknown): ShortcutError {
  return error === "needsModifier" ||
    (typeof error === "string" && Object.hasOwn(shortcutErrorMessages, error))
    ? (error as ShortcutError)
    : "saveFailed";
}
