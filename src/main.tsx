import { getCurrentWindow } from "@tauri-apps/api/window";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App, { type View } from "./App";
import "./styles.css";

// 窓の名前（tauri.conf.json の label）が、出す画面の名前になる
const view: View = getCurrentWindow().label === "settings" ? "settings" : "panel";

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App view={view} />
  </StrictMode>,
);
