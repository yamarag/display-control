import { formatShortcut, readShortcut } from "./shortcut";

it.each([
  ["Control+Alt+Digit1", "⌃⌥1", "Ctrl+Alt+1"],
  ["Control+Alt+Shift+Super+KeyA", "⌃⌥⇧⌘A", "Ctrl+Alt+Shift+Win+A"],
  ["Alt+ArrowLeft", "⌥←", "Alt+←"],
  ["Super+F5", "⌘F5", "Win+F5"],
])("%s は Mac で %s、Windows で %s", (accelerator, mac, windows) => {
  expect(formatShortcut(accelerator, "mac")).toBe(mac);
  expect(formatShortcut(accelerator, "windows")).toBe(windows);
});

const pressed = (code: string, init: KeyboardEventInit = {}) =>
  new KeyboardEvent("keydown", { code, ...init });

describe("押したキーを読む", () => {
  it.each<[string, KeyboardEvent]>([
    ["Control+Alt+Digit1", pressed("Digit1", { ctrlKey: true, altKey: true })],
    [
      "Control+Alt+Shift+Super+KeyA",
      pressed("KeyA", { ctrlKey: true, altKey: true, shiftKey: true, metaKey: true }),
    ],
    ["Super+Space", pressed("Space", { metaKey: true })],
    // Option や日本語入力で文字が変わっても、押したキーで決める
    ["Alt+Digit1", pressed("Digit1", { altKey: true, key: "¡" })],
    ["Control+KeyA", pressed("KeyA", { ctrlKey: true, key: "Process" })],
  ])("%s", (accelerator, event) => {
    expect(readShortcut(event)).toEqual({ accelerator });
  });

  it("Control・Alt・Super のどれもなければ needsModifier", () => {
    expect(readShortcut(pressed("KeyA"))).toEqual({ error: "needsModifier" });
    expect(readShortcut(pressed("KeyA", { shiftKey: true }))).toEqual({ error: "needsModifier" });
    expect(readShortcut(pressed("F5"))).toEqual({ error: "needsModifier" });
  });

  it.each([
    pressed("ControlLeft", { ctrlKey: true }),
    pressed("AltRight", { altKey: true, ctrlKey: true }),
    pressed("ShiftLeft", { shiftKey: true }),
    pressed("MetaRight", { metaKey: true }),
    pressed("CapsLock"),
  ])("修飾キー $code だけなら null", (event) => {
    expect(readShortcut(event)).toBeNull();
  });
});
