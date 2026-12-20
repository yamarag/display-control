import { LogicalSize } from "@tauri-apps/api/dpi";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App, { type View } from "./App";
import { tauriBackend } from "./lib/backend";
import { fitWindowHeight } from "./lib/fitWindowHeight";
import { detectPlatform } from "./lib/platform";
import "./styles.css";

/** tauri.conf.json の panel の幅 */
const PANEL_WIDTH = 320;

const currentWindow = getCurrentWindow();
// 窓の名前（tauri.conf.json の label）が、出す画面の名前になる
const view: View = currentWindow.label === "settings" ? "settings" : "panel";
const platform = detectPlatform(navigator.userAgent);
const root = document.getElementById("root")!;

document.documentElement.dataset.platform = platform;

createRoot(root).render(
  <StrictMode>
    <App view={view} backend={tauriBackend} platform={platform} />
  </StrictMode>,
);

if (view === "panel") {
  fitWindowHeight(root, (height) => {
    // 最初の描画の前は、まだ中身がない
    if (height > 0) void currentWindow.setSize(new LogicalSize(PANEL_WIDTH, height));
  });
}
