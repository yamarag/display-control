import { useId, useRef } from "react";
import { ConnectorIcon } from "@/components/ConnectorIcon";
import type { MonitorInput } from "@/lib/backend";
import { cn } from "@/lib/utils";

const focusRing =
  "focus-visible:outline-2 focus-visible:-outline-offset-1 focus-visible:outline-focus";

export const RECORDING_PROMPT = "キーを押してください";

/** 1つの入力の行：記録する欄、「消す」、文言 */
export function ShortcutField({
  input,
  label,
  shortcut,
  recording,
  message,
  onRecord,
  onClear,
}: {
  input: MonitorInput;
  /** 読み上げる名前。機種の名前も入れて、ほかの機種の同じ入力と聞き分けられるようにする */
  label: string;
  shortcut: string | null;
  recording: boolean;
  message: string | null;
  onRecord: () => void;
  onClear: () => void;
}) {
  const field = useRef<HTMLButtonElement>(null);
  const valueId = useId();
  const messageId = useId();

  return (
    <li>
      <div className="flex items-center gap-3.5">
        <ConnectorIcon connector={input.connector} className="flex-none text-symbol" />
        <span className="flex-1 text-[15px]/5.5 font-semibold">{input.name}</span>
        <button
          ref={field}
          type="button"
          aria-label={label}
          aria-describedby={`${valueId} ${messageId}`}
          data-recording={recording || undefined}
          className={cn(
            focusRing,
            "h-7.5 w-58 truncate rounded-row border border-line bg-key px-2.5 text-left text-[13px]/5 tabular-nums not-data-recording:hover:border-symbol data-recording:border-accent data-recording:bg-accent data-recording:text-on-accent data-recording:outline-none",
          )}
          // 押し直しで欄がフォーカスを失って、記録が途切れないようにする
          onMouseDown={(event) => event.preventDefault()}
          onClick={() => {
            // Mac の WebKit は、押したボタンにフォーカスを移さない
            field.current?.focus();
            onRecord();
          }}
        >
          <span id={valueId}>{recording ? RECORDING_PROMPT : shortcut}</span>
        </button>
        {/* 消すものがなくても、ほかの欄とそろうように場所を取っておく */}
        <div className="-mr-2 w-11 flex-none">
          {shortcut && (
            <button
              type="button"
              aria-label={`${label} のショートカットを消す`}
              className={cn(
                focusRing,
                "w-full rounded-row py-1 text-[13px]/5 text-muted hover:text-text",
              )}
              onClick={() => {
                // 「消す」はなくなるので、先にフォーカスを欄へ移す
                field.current?.focus();
                onClear();
              }}
            >
              消す
            </button>
          )}
        </div>
      </div>
      {/* 文言が出ても配置がずれないように、1行分の場所をいつも取っておく */}
      <p id={messageId} role="status" className="min-h-5 pt-1 pl-11 text-xs/4">
        {message}
      </p>
    </li>
  );
}
