import { type RefObject, useCallback, useEffect, useState } from "react";
import type { Backend, ShortcutState } from "./backend";

/**
 * 入力ごとのショートカット。どの窓で変えても追いつく。`receive` には、コマンドの答えを渡す。
 * ショートカットを止める画面は、止めている間だけ true になる `pausedRef` を渡す。
 */
export function useShortcuts(backend: Backend, pausedRef?: RefObject<boolean>) {
  const [shortcuts, setShortcuts] = useState<ShortcutState[]>([]);

  const receive = useCallback(
    (states: ShortcutState[]) => {
      const isPaused = pausedRef?.current;
      setShortcuts((before) => (isPaused ? keepInUse(before, states) : states));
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

/** 止めている間の状態には `inUse` が入らないので、組み合わせが前と同じなら、前の印を残す */
function keepInUse(before: ShortcutState[], states: ShortcutState[]): ShortcutState[] {
  return states.map((state) => {
    const previous = before.find(({ target }) => target === state.target);
    return previous?.error && previous.accelerator === state.accelerator
      ? { ...state, error: previous.error }
      : state;
  });
}
