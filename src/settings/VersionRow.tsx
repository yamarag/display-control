import { useEffect, useState } from "react";
import { smallButton } from "@/components/smallButton";
import type { Backend, UpdateState } from "@/lib/backend";
import { describeUpdate, useUpdate } from "@/lib/useUpdate";

/** 今の版の番号と、更新の確認（配っている OS だけ）。パネルで「あとで」を押した後も、ここからは更新できる */
export function VersionRow({ backend }: { backend: Backend }) {
  const { state } = useUpdate(backend);
  /** 窓を開いてから、確かめ終わった */
  const [checked, setChecked] = useState(false);

  useEffect(() => backend.onWindowOpened(() => setChecked(false)), [backend]);

  if (!state) return null;

  const check = async () => {
    setChecked(false);
    await backend.checkForUpdate();
    setChecked(true);
  };
  const { message, action } = state.newVersion
    ? describeUpdate(state)
    : describeCheck(state, checked);

  return (
    <div className="flex min-h-11 shrink-0 items-center gap-3 border-t border-line pr-3 pl-5 text-xs/4">
      <p className="text-muted tabular-nums">バージョン {state.currentVersion}</p>
      <p role="status" className="min-w-0 flex-1 truncate text-right tabular-nums">
        {message}
      </p>
      {action && (
        <button
          type="button"
          className={state.newVersion ? smallButton.primary : smallButton.quiet}
          onClick={() => void (state.newVersion ? backend.installUpdate() : check())}
        >
          {action}
        </button>
      )}
    </div>
  );
}

function describeCheck({ delivered, phase, problem }: UpdateState, checked: boolean) {
  if (!delivered) return { message: null, action: null };
  if (phase === "checking") return { message: "確かめています…", action: null };
  const result = problem === "checkFailed" ? "確かめられませんでした" : "最新の版です";
  return { message: checked ? result : null, action: "更新を確かめる" };
}
