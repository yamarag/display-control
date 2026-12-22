import { useEffect, useState } from "react";
import type { Backend, UpdateState } from "./backend";

/** 更新の状態。`opened` は、窓を最後に開いた時点のもの。どちらも、最初の答えが届くまで null */
export function useUpdate(backend: Backend) {
  const [state, setState] = useState<UpdateState | null>(null);
  const [opened, setOpened] = useState<UpdateState | null>(null);

  useEffect(() => {
    const load = () => {
      backend.getUpdateState().then((state) => {
        setState(state);
        setOpened(state);
      }, console.error);
    };
    load();
    const unsubscribes = [backend.onUpdateChanged(setState), backend.onWindowOpened(load)];
    return () => unsubscribes.forEach((unsubscribe) => unsubscribe());
  }, [backend]);

  return { state, opened };
}

/** 新しい版があるときの文言とボタン。入れ替えている間は、押せるものがない */
export function describeUpdate({ newVersion, phase, problem }: UpdateState) {
  if (phase === "installing") return { message: "更新しています…", action: null };
  if (problem === "installFailed") return { message: "更新できませんでした", action: "もう一度" };
  return { message: `新しい版 ${newVersion}`, action: "更新する" };
}
