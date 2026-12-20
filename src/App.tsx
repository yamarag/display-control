import type { Backend } from "./lib/backend";
import type { Platform } from "./lib/platform";
import { Panel } from "./panel/Panel";
import { Settings } from "./settings/Settings";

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
    <Settings backend={backend} platform={platform} />
  );
}
