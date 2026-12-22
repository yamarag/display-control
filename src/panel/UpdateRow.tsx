import { smallButton } from "@/components/smallButton";
import type { Backend, UpdateState } from "@/lib/backend";
import { describeUpdate, useUpdate } from "@/lib/useUpdate";

const isOffered = (state: UpdateState | null) => !!state?.newVersion && !state.dismissed;

/**
 * 新しい版の知らせ。切り替えの邪魔をしないように、パネルのいちばん下に置き、
 * 開いている間に見つかった版は、次に開くまで出さない。
 */
export function UpdateRow({ backend }: { backend: Backend }) {
  const { state, opened } = useUpdate(backend);
  if (!state || !isOffered(state) || !isOffered(opened)) return null;

  const { message, action } = describeUpdate(state);
  return (
    <div
      role="group"
      aria-label="アプリの更新"
      className="mx-2 flex min-h-11 shrink-0 items-center gap-1 border-t border-line pr-1 pl-3"
    >
      <p role="status" className="min-w-0 flex-1 truncate text-[13px]/5 tabular-nums">
        {message}
      </p>
      {action && (
        <>
          <button
            type="button"
            className={smallButton.quiet}
            onClick={() => void backend.dismissUpdate()}
          >
            あとで
          </button>
          <button
            type="button"
            className={smallButton.primary}
            onClick={() => void backend.installUpdate()}
          >
            {action}
          </button>
        </>
      )}
    </div>
  );
}
