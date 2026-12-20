import type { Backend } from "./lib/backend";
import type { Platform } from "./lib/platform";
import { Panel } from "./panel/Panel";

export type View = "panel" | "settings";

export default function App({
  view,
  backend,
  platform,
}: {
  view: View;
  backend: Backend;
  platform: Platform;
}) {
  return view === "panel" ? (
    <Panel backend={backend} platform={platform} />
  ) : (
    <main aria-label="ショートカットの設定" />
  );
}
