import { useEffect, useState } from "react";
import { MonitorNotice } from "@/components/MonitorNotice";
import { rowStyle } from "@/components/rowStyle";
import type { Backend, SwitchResult } from "@/lib/backend";
import { toSwitchError } from "@/lib/messages";
import type { Platform } from "@/lib/platform";
import { formatShortcut } from "@/lib/shortcut";
import { useConnectedMonitors } from "@/lib/useConnectedMonitors";
import { useShortcuts } from "@/lib/useShortcuts";
import { cn } from "@/lib/utils";
import { arcPanelWidth } from "./arc";
import { ArcInputs } from "./ArcInputs";
import { ListInputs } from "./ListInputs";
import { UpdateRow } from "./UpdateRow";

/** 光っている時間。styles.css の `--animate-lit` と同じ長さにする */
const LIT_MS = 900;

export function Panel({ backend, platform }: { backend: Backend; platform: Platform }) {
  const { found, search } = useConnectedMonitors(backend);
  const { shortcuts } = useShortcuts(backend);
  const { result, setResult } = useSwitchResult(backend);

  // 押した入力のモニターが見つからなかったら、並びが古いので探し直す。
  // 探し直しは結果を出さないので、繰り返しにはならない
  useEffect(() => {
    if (result?.error === "monitorNotFound") search();
  }, [result, search]);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") void backend.hidePanel();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [backend]);

  const monitors = found?.monitors ?? [];
  const problem = result?.error ?? found?.problem;

  const press = (target: string) =>
    backend
      .switchInput(target)
      .catch((error: unknown) => setResult({ target, error: toSwitchError(error) }));

  const shortcutOf = (target: string) => {
    const state = shortcuts.find((shortcut) => shortcut.target === target);
    // 登録できなかった組み合わせは効かないので、添えない
    return state?.accelerator && !state.error ? formatShortcut(state.accelerator, platform) : null;
  };

  const inputs = {
    named: monitors.length > 1,
    litTarget: result && !result.error ? result.target : null,
    shortcutOf,
    onPress: press,
  };
  const notice = {
    error: problem,
    missing: found?.problem,
    onSearch: () => {
      setResult(null);
      search();
    },
  };
  const openSettings = () => void backend.openSettings();

  if (platform === "windows") {
    return (
      <main
        aria-label="入力を切り替える"
        style={{ width: arcPanelWidth(monitors) }}
        className="flex max-h-(--screen-height) cursor-default flex-col rounded-panel border border-edge bg-panel text-text select-none"
      >
        {monitors.length > 0 && (
          <div className="min-h-0 overflow-y-auto px-4 pt-4">
            {monitors.map((monitor) => (
              <ArcInputs key={monitor.id} monitor={monitor} {...inputs} />
            ))}
          </div>
        )}
        {/* 文言が出ても配置がずれないように、「設定」の横に3行分の場所をいつも取っておく */}
        <div
          className={cn("flex shrink-0 items-end pr-2 pb-2", found?.problem ? "flex-col" : "-mt-2")}
        >
          <div className={cn("min-w-0", found?.problem ? "w-full" : "flex-1")}>
            <MonitorNotice {...notice} className="min-h-12 pr-1" />
          </div>
          <button
            type="button"
            className="flex-none rounded-row px-3 py-1.5 text-xs/4 font-light text-muted hover:text-text focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-focus"
            onClick={openSettings}
          >
            設定
          </button>
        </div>
        <UpdateRow backend={backend} />
      </main>
    );
  }

  return (
    <main
      aria-label="入力を切り替える"
      className="flex max-h-(--screen-height) w-80 cursor-default flex-col rounded-panel bg-panel text-text select-none"
    >
      {monitors.length > 0 && (
        <div className="min-h-0 overflow-y-auto mask-b-from-[calc(100%-8px)] p-2">
          {monitors.map((monitor) => (
            <ListInputs key={monitor.id} monitor={monitor} {...inputs} />
          ))}
        </div>
      )}
      {/* 文言が出ても配置がずれないように、並びの下には2行分の場所をいつも取っておく */}
      <MonitorNotice {...notice} className="min-h-9" />
      <div className="mx-2 shrink-0 border-t border-line py-1.5">
        <button
          type="button"
          className={cn(rowStyle, "py-2 text-[13px]/5 text-muted")}
          onClick={openSettings}
        >
          ショートカットを設定…
        </button>
      </div>
      <UpdateRow backend={backend} />
    </main>
  );
}

/** 最後の結果。送れた合図は少しして消し、窓を開き直したら前の結果は忘れる */
function useSwitchResult(backend: Backend) {
  const [result, setResult] = useState<SwitchResult | null>(null);

  useEffect(() => backend.onSwitchResult(setResult), [backend]);
  useEffect(() => backend.onWindowOpened(() => setResult(null)), [backend]);
  useEffect(() => {
    if (!result || result.error) return;
    const timer = setTimeout(() => setResult(null), LIT_MS);
    return () => clearTimeout(timer);
  }, [result]);

  return { result, setResult };
}
