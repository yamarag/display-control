import { Fragment } from "react";
import type { SwitchError } from "@/lib/backend";
import { switchErrorMessages } from "@/lib/messages";
import type { MissingReason } from "@/lib/useConnectedMonitors";
import { cn } from "@/lib/utils";
import { rowStyle } from "./rowStyle";

/**
 * モニターについての案内。1台も出せないとき（`missing`）は、探し直すボタンと補足も出す。
 * 文言の要素は、出たときに読み上げられるように、空のときも置いておく。
 */
export function MonitorNotice({
  error,
  missing,
  className,
  onSearch,
}: {
  error: SwitchError | null | undefined;
  missing: MissingReason | null | undefined;
  /** 1台以上出しているときの、文言の場所 */
  className?: string;
  onSearch: () => void;
}) {
  return (
    <>
      <p
        role="status"
        className={cn(
          "shrink-0 px-5 text-balance",
          missing ? "pt-4 text-[13px]/5 wrap-anywhere break-keep" : cn("text-xs/4", className),
        )}
      >
        {error && breakable(switchErrorMessages[error])}
      </p>
      {missing && (
        <div className="px-2 pt-2">
          <button
            type="button"
            className={cn(rowStyle, "py-2 text-[13px]/5 font-semibold text-symbol")}
            onClick={onSearch}
          >
            もう一度探す
          </button>
          {missing === "monitorNotFound" && (
            <p className="px-3 pt-1 pb-2 text-xs/4 wrap-anywhere break-keep text-muted">
              EV2785 は、モニターの USB-C の口につないだ PC からだけ切り替えられます
            </p>
          )}
        </div>
      )}
    </>
  );
}

/** WebKit は `break-keep` のとき「。」や「、」の後で折り返さないので、折り返せる場所を教える */
function breakable(message: string) {
  return message.split(/(?<=[、。])/).map((phrase, index) => (
    <Fragment key={index}>
      {index > 0 && <wbr />}
      {phrase}
    </Fragment>
  ));
}
