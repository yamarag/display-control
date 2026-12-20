import type {
  Backend,
  MonitorInfo,
  MonitorInput,
  ShortcutState,
  SwitchResult,
} from "@/lib/backend";

const connectors: Record<string, MonitorInput["connector"]> = {
  "USB-C": "usbC",
  DisplayPort: "displayPort",
};

export function monitor(id: string, name: string, inputs: string[]): MonitorInfo {
  return {
    id,
    name,
    inputs: inputs.map((input) => ({
      target: `${id}/${input}`,
      name: input,
      connector: connectors[input] ?? "hdmi",
    })),
  };
}

/** 好きなときに答えられる約束 */
export function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (error: unknown) => void;
  const promise = new Promise<T>((done, fail) => {
    resolve = done;
    reject = fail;
  });
  return { promise, resolve, reject };
}

function channel<T>() {
  const listeners = new Set<(payload: T) => void>();
  return {
    listeners,
    on: (listener: (payload: T) => void) => {
      listeners.add(listener);
      return () => void listeners.delete(listener);
    },
    send: (payload: T) => listeners.forEach((listener) => listener(payload)),
  };
}

/** モニターにつながらない `Backend`。変えたショートカットは覚える。イベントは `send…` で起こす */
export function fakeBackend(monitors: MonitorInfo[] = [], shortcuts: ShortcutState[] = []) {
  const windowOpened = channel<void>();
  const switchResult = channel<SwitchResult>();
  const shortcutsChanged = channel<ShortcutState[]>();
  const backend = {
    connectedMonitors: vi.fn<Backend["connectedMonitors"]>(async () => monitors),
    switchInput: vi.fn<Backend["switchInput"]>(async () => {}),
    getShortcuts: vi.fn<Backend["getShortcuts"]>(async () => shortcuts),
    setShortcut: vi.fn<Backend["setShortcut"]>(async (target, accelerator) => {
      shortcuts = shortcuts.map((state) =>
        state.target === target ? { target, accelerator, error: null } : state,
      );
      return shortcuts;
    }),
    setShortcutsPaused: vi.fn<Backend["setShortcutsPaused"]>(async () => {}),
    openSettings: vi.fn<Backend["openSettings"]>(async () => {}),
    hidePanel: vi.fn<Backend["hidePanel"]>(async () => {}),
    onWindowOpened: windowOpened.on,
    onSwitchResult: switchResult.on,
    onShortcutsChanged: shortcutsChanged.on,
  } satisfies Backend;
  return {
    backend,
    sendWindowOpened: () => windowOpened.send(),
    sendSwitchResult: switchResult.send,
    sendShortcutsChanged: shortcutsChanged.send,
    listenerCount: () =>
      windowOpened.listeners.size + switchResult.listeners.size + shortcutsChanged.listeners.size,
  };
}
