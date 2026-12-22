import { LogicalSize } from "@tauri-apps/api/dpi";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App, { type View } from "./App";
import { tauriBackend } from "./lib/backend";
import { fitWindow } from "./lib/fitWindow";
import { detectPlatform, previewPlatform } from "./lib/platform";
import "./styles.css";

const currentWindow = getCurrentWindow();
// 窓の名前（tauri.conf.json の label）が、出す画面の名前になる
const view: View = currentWindow.label === "settings" ? "settings" : "panel";
const platform =
  (import.meta.env.DEV && previewPlatform(window.location.search)) ||
  detectPlatform(navigator.userAgent);
const root = document.getElementById("root")!;

document.documentElement.dataset.platform = platform;

createRoot(root).render(
  <StrictMode>
    <App view={view} backend={tauriBackend} platform={platform} />
  </StrictMode>,
);

if (view === "panel") {
  // 幅は中身が決める（Windows は、入力の多い機種で広がる）
  root.style.width = "max-content";
  fitWindow(root, (width, height) => {
    // 最初の描画の前は、まだ中身がない
    if (height > 0) void currentWindow.setSize(new LogicalSize(width, height));
  });
}
