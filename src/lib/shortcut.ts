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
