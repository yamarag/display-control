import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";

export type SwitchError =
  "monitorNotFound" | "sameModelTwice" | "sharedShortcut" | "sendFailed" | "unsupported";

export type ShortcutError = "invalid" | "needsModifier" | "duplicate" | "inUse" | "saveFailed";

export interface MonitorInput {
  /** 「機種/入力」。`switchInput` と `setShortcut` にそのまま渡す */
  target: string;
  name: string;
  connector: "usbC" | "displayPort" | "hdmi";
}

export interface MonitorInfo {
  id: string;
  name: string;
  inputs: MonitorInput[];
}

export interface ShortcutState {
  target: string;
  accelerator: string | null;
  error: ShortcutError | null;
}

export interface SwitchResult {
  /** ショートカットで、送る入力が1つに決まらなかったときは null */
  target: string | null;
  error: SwitchError | null;
}

export interface UpdateState {
  currentVersion: string;
  /** この OS に更新を配っている。false なら、確かめることもない */
  delivered: boolean;
  /** 今より新しい版。なければ null */
  newVersion: string | null;
  /** 「あとで」を押した。次の起動まで続く */
  dismissed: boolean;
  phase: "idle" | "checking" | "installing";
  problem: "checkFailed" | "installFailed" | null;
}

/** Rust のコマンドとイベントの窓口。`on…` は、受け取るのをやめる関数を返す */
export interface Backend {
  connectedMonitors(): Promise<MonitorInfo[]>;
  /** 結果は `onSwitchResult` に届く。続けて押したとみなされたときは、何も届かない */
  switchInput(target: string): Promise<void>;
  getShortcuts(): Promise<ShortcutState[]>;
  setShortcut(target: string, accelerator: string | null): Promise<ShortcutState[]>;
  /** 設定の窓が前に出ていないときに止めようとすると、"notFocused" で失敗する */
  setShortcutsPaused(paused: boolean): Promise<void>;
  openSettings(): Promise<void>;
  hidePanel(): Promise<void>;
  getUpdateState(): Promise<UpdateState>;
  /** 確かめ終わると返る。結果は `onUpdateChanged` に届く */
  checkForUpdate(): Promise<void>;
  /** 入れ替えられたら、アプリが開き直る。失敗は `onUpdateChanged` に届く */
  installUpdate(): Promise<void>;
  dismissUpdate(): Promise<void>;
  onWindowOpened(cb: () => void): () => void;
  onSwitchResult(cb: (r: SwitchResult) => void): () => void;
  onShortcutsChanged(cb: (s: ShortcutState[]) => void): () => void;
  onUpdateChanged(cb: (s: UpdateState) => void): () => void;
}

/**
 * この窓に届くイベントだけを受け取る（全体の `listen` には、ほかの窓の `window-opened` も届く）。
 * 登録が終わる前にやめても、後から届くことはない。
 */
function subscribe<T>(event: string, cb: (payload: T) => void): () => void {
  let active = true;
  const registered = getCurrentWindow().listen<T>(event, ({ payload }) => {
    if (active) cb(payload);
  });
  return () => {
    active = false;
    void registered.then((unlisten) => unlisten());
  };
}

export const tauriBackend: Backend = {
  connectedMonitors: () => invoke("connected_monitors"),
  switchInput: (target) => invoke("switch_input", { target }),
  getShortcuts: () => invoke("get_shortcuts"),
  setShortcut: (target, accelerator) => invoke("set_shortcut", { target, accelerator }),
  setShortcutsPaused: (paused) => invoke("set_shortcuts_paused", { paused }),
  openSettings: () => invoke("open_settings"),
  hidePanel: () => invoke("hide_panel"),
  getUpdateState: () => invoke("get_update_state"),
  checkForUpdate: () => invoke("check_for_update"),
  installUpdate: () => invoke("install_update"),
  dismissUpdate: () => invoke("dismiss_update"),
  onWindowOpened: (cb) => subscribe<null>("window-opened", () => cb()),
  onSwitchResult: (cb) => subscribe("switch-result", cb),
  onShortcutsChanged: (cb) => subscribe("shortcuts-changed", cb),
  onUpdateChanged: (cb) => subscribe("update-changed", cb),
};
