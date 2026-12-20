import { formatShortcut } from "./shortcut";

it.each([
  ["Control+Alt+Digit1", "⌃⌥1", "Ctrl+Alt+1"],
  ["Control+Alt+Shift+Super+KeyA", "⌃⌥⇧⌘A", "Ctrl+Alt+Shift+Win+A"],
  ["Alt+ArrowLeft", "⌥←", "Alt+←"],
  ["Super+F5", "⌘F5", "Win+F5"],
])("%s は Mac で %s、Windows で %s", (accelerator, mac, windows) => {
  expect(formatShortcut(accelerator, "mac")).toBe(mac);
  expect(formatShortcut(accelerator, "windows")).toBe(windows);
});
