import { useCallback, useEffect, useRef, useState } from "react";
import type { Backend, ShortcutError } from "@/lib/backend";
import { toShortcutError } from "@/lib/messages";
import { useShortcuts } from "@/lib/useShortcuts";
import { recordKeys } from "./recordKeys";

/**
 * ショートカットの記録と削除。
 *
 * 記録の間はショートカットを止めるので、「止める・記録する・変える・戻す」を1つの仕事にして、
 * 前の仕事が終わってから次を始める。どの段階でやめても、止めた仕事は必ず戻して終わる。
 */
export function useShortcutSettings(backend: Backend) {
  const paused = useRef(false);
  const { shortcuts, receive } = useShortcuts(backend, paused);
  const [recording, setRecording] = useState<string | null>(null);
  const [failures, setFailures] = useState<Partial<Record<string, ShortcutError>>>({});
  const current = useRef<{ target: string; keys: ReturnType<typeof recordKeys> } | null>(null);
  const lastJob = useRef(Promise.resolve());

  const stop = useCallback(() => current.current?.keys.stop(), []);

  useEffect(() => {
    const unsubscribe = backend.onWindowOpened(() => {
      stop();
      setFailures({});
    });
    return () => {
      unsubscribe();
      stop();
    };
  }, [backend, stop]);

  const enqueue = (job: () => Promise<void>) => {
    lastJob.current = lastJob.current.then(job).catch(console.error);
  };

  const setFailure = (target: string, error: ShortcutError | undefined) =>
    setFailures((failures) => ({ ...failures, [target]: error }));

  const change = async (target: string, accelerator: string | null) => {
    try {
      receive(await backend.setShortcut(target, accelerator), accelerator);
      setFailure(target, undefined);
    } catch (error) {
      setFailure(target, toShortcutError(error));
    }
  };

  const record = (target: string) => {
    if (current.current?.target === target && current.current.keys.isOpen()) return;
    stop();
    setFailure(target, undefined);
    const keys = recordKeys({
      onNeedsModifier: () => setFailure(target, "needsModifier"),
      onStop: () => setRecording(null),
    });
    current.current = { target, keys };

    enqueue(async () => {
      if (keys.isStopped()) return;
      paused.current = true;
      try {
        await backend.setShortcutsPaused(true);
      } catch {
        // 窓が前に出ていない。何も止まっていない
        paused.current = false;
        keys.stop();
        return;
      }
      if (keys.listen()) setRecording(target);
      const accelerator = await keys.shortcut;
      if (accelerator) await change(target, accelerator);
      setRecording(null);
      // 押したままで戻すと、キーの繰り返しで、記録したばかりのショートカットが効くおそれがある
      await keys.released;
      keys.finish();
      try {
        await backend.setShortcutsPaused(false);
      } finally {
        paused.current = false;
      }
      receive(await backend.getShortcuts());
    });
  };

  const clear = (target: string) => {
    stop();
    setFailure(target, undefined);
    enqueue(() => change(target, null));
  };

  return { shortcuts, recording, failures, record, clear };
}
