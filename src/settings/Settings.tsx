import { useId } from "react";
import { MonitorNotice } from "@/components/MonitorNotice";
import type { Backend, MonitorInfo, MonitorInput } from "@/lib/backend";
import { shortcutErrorMessage } from "@/lib/messages";
import type { Platform } from "@/lib/platform";
import { formatShortcut } from "@/lib/shortcut";
import { useConnectedMonitors } from "@/lib/useConnectedMonitors";
import { RECORDING_PROMPT, ShortcutField } from "./ShortcutField";
import { useShortcutSettings } from "./useShortcutSettings";
import { VersionRow } from "./VersionRow";

const SHARED_MESSAGE = "もう1台のモニターと同じです。両方つないでいる間は使えません";

export function Settings({ backend, platform }: { backend: Backend; platform: Platform }) {
  const { found, search } = useConnectedMonitors(backend);
  const { shortcuts, recording, failures, record, clear } = useShortcutSettings(backend);

  const monitors = found?.monitors ?? [];
  const stateOf = (target: string) => shortcuts.find((shortcut) => shortcut.target === target);

  const isShared = (monitor: MonitorInfo, accelerator: string) =>
    monitors.some(
      ({ id, inputs }) =>
        id !== monitor.id &&
        inputs.some(({ target }) => stateOf(target)?.accelerator === accelerator),
    );

  const messageOf = (monitor: MonitorInfo, { target }: MonitorInput) => {
    const state = stateOf(target);
    // 記録している間は、前の組み合わせについての文言を出さない
    const error = failures[target] ?? (recording === target ? null : state?.error);
    if (error) return shortcutErrorMessage(error, platform);
    if (recording === target || !state?.accelerator) return null;
    return isShared(monitor, state.accelerator) ? SHARED_MESSAGE : null;
  };

  return (
    <main
      aria-label="ショートカットの設定"
      className="flex h-screen cursor-default flex-col bg-window text-text select-none"
    >
      <div className="min-h-0 flex-1 overflow-y-auto">
        <MonitorNotice error={found?.problem} missing={found?.problem} onSearch={search} />
        {monitors.map((monitor) => (
          <MonitorShortcuts key={monitor.id} monitor={monitor}>
            {monitor.inputs.map((input) => {
              const accelerator = stateOf(input.target)?.accelerator;
              return (
                <ShortcutField
                  key={input.target}
                  input={input}
                  label={`${monitor.name} ${input.name}`}
                  shortcut={accelerator ? formatShortcut(accelerator, platform) : null}
                  recording={recording === input.target}
                  message={messageOf(monitor, input)}
                  onRecord={() => record(input.target)}
                  onClear={() => clear(input.target)}
                />
              );
            })}
          </MonitorShortcuts>
        ))}
        {/* 欄の中の変化は読み上げられないことがあるので、ここでも伝える */}
        <p role="status" className="sr-only">
          {recording && RECORDING_PROMPT}
        </p>
      </div>
      <VersionRow backend={backend} />
    </main>
  );
}

function MonitorShortcuts({
  monitor,
  children,
}: {
  monitor: MonitorInfo;
  children: React.ReactNode;
}) {
  const headingId = useId();
  return (
    <section className="px-5 pt-4 pb-2">
      <h2 id={headingId} className="pb-2 text-xs/4 font-semibold text-muted">
        {monitor.name}
      </h2>
      {/* 印を消した一覧は、role がないと Safari が一覧として読み上げない */}
      <ul role="list" aria-labelledby={headingId} className="flex flex-col gap-2">
        {children}
      </ul>
    </section>
  );
}
