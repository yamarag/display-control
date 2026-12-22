import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { tauriBackend } from "./backend";

const calls: { command: string; args: unknown }[] = [];

beforeEach(() => {
  calls.length = 0;
  mockWindows("panel");
  mockIPC(
    (command, args) => {
      calls.push({ command, args });
      if (command === "set_shortcuts_paused") throw "notFocused";
    },
    { shouldMockEvents: true },
  );
});

afterEach(clearMocks);

it("Rust のコマンドを、決まった名前と引数で呼ぶ", async () => {
  await tauriBackend.connectedMonitors();
  await tauriBackend.switchInput("45gx950a/usbC");
  await tauriBackend.getShortcuts();
  await tauriBackend.setShortcut("45gx950a/usbC", null);
  await tauriBackend.openSettings();
  await tauriBackend.hidePanel();
  await tauriBackend.getUpdateState();
  await tauriBackend.checkForUpdate();
  await tauriBackend.installUpdate();
  await tauriBackend.dismissUpdate();
  expect(calls).toEqual([
    { command: "connected_monitors", args: {} },
    { command: "switch_input", args: { target: "45gx950a/usbC" } },
    { command: "get_shortcuts", args: {} },
    { command: "set_shortcut", args: { target: "45gx950a/usbC", accelerator: null } },
    { command: "open_settings", args: {} },
    { command: "hide_panel", args: {} },
    { command: "get_update_state", args: {} },
    { command: "check_for_update", args: {} },
    { command: "install_update", args: {} },
    { command: "dismiss_update", args: {} },
  ]);
});

it("止められなかったときは、その理由で失敗する", async () => {
  await expect(tauriBackend.setShortcutsPaused(true)).rejects.toBe("notFocused");
  expect(calls).toEqual([{ command: "set_shortcuts_paused", args: { paused: true } }]);
});

it("イベントの中身を渡し、やめた後は渡さない", async () => {
  const received = vi.fn();
  const stop = tauriBackend.onSwitchResult(received);
  await vi.waitFor(async () => {
    await emit("switch-result", { target: null, error: "sendFailed" });
    expect(received).toHaveBeenCalledWith({ target: null, error: "sendFailed" });
  });
  received.mockClear();
  stop();
  await emit("switch-result", { target: null, error: "sendFailed" });
  expect(received).not.toHaveBeenCalled();
});

it("登録が終わる前にやめても、後から届かない", async () => {
  const received = vi.fn();
  tauriBackend.onWindowOpened(received)();
  await new Promise((resolve) => setTimeout(resolve));
  await emit("window-opened");
  expect(received).not.toHaveBeenCalled();
});
