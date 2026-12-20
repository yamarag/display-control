import { useEffect, useId, useState } from "react";
import { ConnectorIcon } from "@/components/ConnectorIcon";
import type { Backend, MonitorInfo, MonitorInput, SwitchResult } from "@/lib/backend";
import { switchErrorMessages, toSwitchError } from "@/lib/messages";
import type { Platform } from "@/lib/platform";
import { formatShortcut } from "@/lib/shortcut";
import { useConnectedMonitors } from "@/lib/useConnectedMonitors";
import { useShortcuts } from "@/lib/useShortcuts";
import { cn } from "@/lib/utils";

/** 光っている時間。styles.css の `--animate-lit` と同じ長さにする */
const LIT_MS = 900;

const rowStyle =
  "group flex w-full items-center rounded-row px-3 text-left filled:bg-accent filled:text-on-accent focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-focus filled:focus-visible:-outline-offset-4 filled:focus-visible:outline-on-accent";

export function Panel({ backend, platform }: { backend: Backend; platform: Platform }) {
  const { found, search } = useConnectedMonitors(backend);
  const shortcuts = useShortcuts(backend);
  const { result, setResult } = useSwitchResult(backend);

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

  return (
    <main
      aria-label="入力を切り替える"
      className="flex max-h-(--screen-height) cursor-default flex-col rounded-panel bg-panel text-text select-none"
    >
      {monitors.length > 0 && (
        <div className="min-h-0 overflow-y-auto mask-b-from-[calc(100%-8px)] p-2">
          {monitors.map((monitor) => (
            <MonitorInputs
              key={monitor.id}
              monitor={monitor}
              named={monitors.length > 1}
              litTarget={result && !result.error ? result.target : null}
              shortcutOf={shortcutOf}
              onPress={press}
            />
          ))}
        </div>
      )}
      {/* 文言が出ても配置がずれないように、並びの下には2行分の場所をいつも取っておく */}
      <p
        role="status"
        className={cn(
          "shrink-0 px-5 text-balance",
          monitors.length > 0 ? "min-h-9 text-xs/4" : "pt-4 text-[13px]/5 break-keep",
        )}
      >
        {problem && switchErrorMessages[problem]}
      </p>
      {found?.problem && (
        <div className="px-2 pt-2">
          <button
            type="button"
            className={cn(rowStyle, "py-2 text-[13px]/5 font-semibold text-symbol")}
            onClick={() => {
              setResult(null);
              search();
            }}
          >
            もう一度探す
          </button>
          {found.problem === "monitorNotFound" && (
            <p className="px-3 pt-1 pb-2 text-xs/4 break-keep text-muted">
              EV2785 は、モニターの USB-C の口につないだ PC からだけ切り替えられます
            </p>
          )}
        </div>
      )}
      <div className="mx-2 shrink-0 border-t border-line py-1.5">
        <button
          type="button"
          className={cn(rowStyle, "py-2 text-[13px]/5 text-muted")}
          onClick={() => void backend.openSettings()}
        >
          ショートカットを設定…
        </button>
      </div>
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

function MonitorInputs({
  monitor,
  named,
  litTarget,
  shortcutOf,
  onPress,
}: {
  monitor: MonitorInfo;
  named: boolean;
  litTarget: string | null;
  shortcutOf: (target: string) => string | null;
  onPress: (target: string) => void;
}) {
  const headingId = useId();
  return (
    <section className="not-first:mt-2">
      {named && (
        <h2 id={headingId} className="px-3 pt-1 pb-1 text-xs/4 font-semibold text-muted">
          {monitor.name}
        </h2>
      )}
      {/* 印を消した一覧は、role がないと Safari が一覧として読み上げない */}
      <ul role="list" aria-labelledby={named ? headingId : undefined}>
        {monitor.inputs.map((input) => (
          <li key={input.target}>
            <InputButton
              input={input}
              label={named ? `${monitor.name} ${input.name}` : input.name}
              lit={input.target === litTarget}
              shortcut={shortcutOf(input.target)}
              onPress={() => onPress(input.target)}
            />
          </li>
        ))}
      </ul>
    </section>
  );
}

function InputButton({
  input,
  label,
  lit,
  shortcut,
  onPress,
}: {
  input: MonitorInput;
  label: string;
  lit: boolean;
  shortcut: string | null;
  onPress: () => void;
}) {
  const shortcutId = useId();
  return (
    <button
      type="button"
      aria-label={label}
      aria-describedby={shortcut ? shortcutId : undefined}
      data-lit={lit || undefined}
      className={cn(
        rowStyle,
        "relative gap-3.5 py-2.5 text-[15px]/5.5 font-semibold data-lit:z-10 data-lit:shadow-lit motion-safe:data-lit:animate-lit",
      )}
      onClick={onPress}
    >
      <ConnectorIcon
        connector={input.connector}
        className="flex-none text-symbol group-filled:text-on-accent"
      />
      <span className="flex-1">{input.name}</span>
      {shortcut && (
        <kbd
          id={shortcutId}
          className="rounded-sm bg-key px-1 font-sans text-xs/4.5 font-normal text-muted tabular-nums group-filled:bg-key-filled group-filled:text-on-accent"
        >
          {shortcut}
        </kbd>
      )}
    </button>
  );
}
