import type { Platform } from "./platform";

const modifiers: Record<Platform, Record<string, string>> = {
  mac: { Control: "⌃", Alt: "⌥", Shift: "⇧", Super: "⌘" },
  windows: { Control: "Ctrl", Alt: "Alt", Shift: "Shift", Super: "Win" },
};

const arrows: Record<string, string> = {
  ArrowUp: "↑",
  ArrowDown: "↓",
  ArrowLeft: "←",
  ArrowRight: "→",
};

/** "Control+Alt+Digit1" を、その OS の書き方（⌃⌥1 か Ctrl+Alt+1）にする */
export function formatShortcut(accelerator: string, platform: Platform): string {
  const parts = accelerator
    .split("+")
    .map((part) => modifiers[platform][part] ?? arrows[part] ?? part.replace(/^(Digit|Key)/, ""));
  return parts.join(platform === "mac" ? "" : "+");
}

const modifierKeys = /^(?:(?:Control|Alt|Shift|Meta)(?:Left|Right)|CapsLock)$/;

/**
 * 押したキーを "Control+Alt+Digit1" の形で読む。修飾キーだけなら null。
 * Option や日本語入力で変わる文字ではなく、押したキーの位置（`code`）で決める。
 */
export function readShortcut(
  event: KeyboardEvent,
): { accelerator: string } | { error: "needsModifier" } | null {
  if (modifierKeys.test(event.code)) return null;
  if (!event.ctrlKey && !event.altKey && !event.metaKey) return { error: "needsModifier" };
  const parts = [
    event.ctrlKey && "Control",
    event.altKey && "Alt",
    event.shiftKey && "Shift",
    event.metaKey && "Super",
    event.code,
  ];
  return { accelerator: parts.filter((part) => part !== false).join("+") };
}
