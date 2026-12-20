import { useEffect, useState } from "react";
import type { Backend, ShortcutState } from "./backend";

/** 入力ごとのショートカット。どの窓で変えても追いつく */
export function useShortcuts(backend: Backend): ShortcutState[] {
  const [shortcuts, setShortcuts] = useState<ShortcutState[]>([]);

  useEffect(() => {
    let waiting = true;
    const stop = backend.onShortcutsChanged((states) => {
      waiting = false;
      setShortcuts(states);
    });
    backend.getShortcuts().then((states) => {
      // 待っている間に変更が届いていれば、そちらが新しい
      if (waiting) setShortcuts(states);
    }, console.error);
    return () => {
      waiting = false;
      stop();
    };
  }, [backend]);

  return shortcuts;
}
