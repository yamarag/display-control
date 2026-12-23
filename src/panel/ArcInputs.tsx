import { Fragment, useId } from "react";
import { ConnectorIcon } from "@/components/ConnectorIcon";
import { ignoreKeyRepeat } from "@/components/ignoreKeyRepeat";
import type { MonitorInput } from "@/lib/backend";
import { arcHeight } from "./arc";
import type { MonitorInputsProps } from "./inputs";

/** Windows の並べ方：曲面モニターのような弧 */
export function ArcInputs({ monitor, named, litTarget, shortcutOf, onPress }: MonitorInputsProps) {
  const headingId = useId();
  return (
    <section className="not-first:mt-3">
      {named && (
        <h2 id={headingId} className="pb-3 text-xs/4 font-semibold text-muted">
          {monitor.name}
        </h2>
      )}
      <ul
        role="list"
        aria-labelledby={named ? headingId : undefined}
        className="flex items-end justify-around"
      >
        {monitor.inputs.map((input, index) => (
          <li
            key={input.target}
            className="w-17.5"
            style={{ marginBottom: arcHeight(index, monitor.inputs.length) }}
          >
            <ArcButton
              input={input}
              label={named ? `${monitor.name} ${input.name}` : input.name}
              lit={input.target === litTarget}
              shortcut={shortcutOf(input.target)}
              onPress={() => onPress(input.target)}
            />
          </li>
        ))}
      </ul>
      <div aria-hidden="true" className="mt-2 h-6.5 rounded-t-[50%_100%] border-t border-curve" />
    </section>
  );
}

function ArcButton({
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
      className="group flex w-full flex-col items-center rounded-row pt-2 pb-1.5 focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-focus"
      onClick={onPress}
      onKeyDown={ignoreKeyRepeat}
    >
      <ConnectorIcon
        connector={input.connector}
        className="text-symbol group-hover:text-text group-data-lit:text-on-accent"
      />
      <span className="mt-2.5 text-xs/4 text-muted group-hover:text-text group-data-lit:text-on-accent">
        {input.connector === "displayPort" ? "DP" : input.name}
      </span>
      {/* 決めていなくても、下の線がそろうように場所を取っておく */}
      <span
        id={shortcutId}
        className="min-h-3.5 text-center text-[10px]/3.5 text-muted tabular-nums"
      >
        {shortcut && breakable(shortcut)}
      </span>
      <span className="mt-2 h-0.75 w-11 rounded-xs bg-bar group-data-lit:w-14 group-data-lit:bg-linear-to-r group-data-lit:from-glow-from group-data-lit:to-glow-to group-data-lit:shadow-lit motion-safe:group-data-lit:animate-lit" />
    </button>
  );
}

/** 長い組み合わせを、「+」の後で折り返せるようにする */
function breakable(shortcut: string) {
  return shortcut.split(/(?<=\+)/).map((key, index) => (
    <Fragment key={index}>
      {index > 0 && <wbr />}
      {key}
    </Fragment>
  ));
}
