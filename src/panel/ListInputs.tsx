import { useId } from "react";
import { ConnectorIcon } from "@/components/ConnectorIcon";
import { ignoreKeyRepeat } from "@/components/ignoreKeyRepeat";
import { rowStyle } from "@/components/rowStyle";
import type { MonitorInput } from "@/lib/backend";
import { cn } from "@/lib/utils";
import type { MonitorInputsProps } from "./inputs";

/** Mac の並べ方：縦の一覧 */
export function ListInputs({ monitor, named, litTarget, shortcutOf, onPress }: MonitorInputsProps) {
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
      onKeyDown={ignoreKeyRepeat}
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
