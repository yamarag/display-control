import { type RefObject, useCallback, useEffect, useState } from "react";
import type { Backend, ShortcutState } from "./backend";

/**
 * 入力ごとのショートカット。どの窓で変えても追いつく。`receive` には、コマンドの答えを渡す。
 * 変えた答えなら、登録できた組み合わせ（`registered`）も渡す。
 * ショートカットを止める画面は、止めている間だけ true になる `pausedRef` を渡す。
 */
export function useShortcuts(backend: Backend, pausedRef?: RefObject<boolean>) {
  const [shortcuts, setShortcuts] = useState<ShortcutState[]>([]);

  const receive = useCallback(
    (states: ShortcutState[], registered?: string | null) => {
      const isPaused = pausedRef?.current;
      setShortcuts((before) => (isPaused ? keepInUse(before, states, registered) : states));
    },
    [pausedRef],
  );

  useEffect(() => {
    let waiting = true;
    const stop = backend.onShortcutsChanged((states) => {
      waiting = false;
      receive(states);
    });
    backend.getShortcuts().then((states) => {
      // 待っている間に変更が届いていれば、そちらが新しい
      if (waiting) receive(states);
    }, console.error);
    return () => {
      waiting = false;
      stop();
    };
  }, [backend, receive]);

  return { shortcuts, receive };
}

/**
 * 止めている間の状態には `inUse` が入らないので、組み合わせが前と同じなら、前の印を残す。
 * いま登録できた組み合わせの印は、どの機種の入力でももう古いので残さない。
 */
function keepInUse(
  before: ShortcutState[],
  states: ShortcutState[],
  registered?: string | null,
): ShortcutState[] {
  return states.map((state) => {
    const previous = before.find(({ target }) => target === state.target);
    return previous?.error &&
      previous.accelerator === state.accelerator &&
      state.accelerator !== registered
      ? { ...state, error: previous.error }
      : state;
  });
}
