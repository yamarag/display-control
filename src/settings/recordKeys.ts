import { readShortcut } from "@/lib/shortcut";

/**
 * 1回の記録の、キーの受け取り。欄が押されてから `stop` まで、キーはすべてここに来て、
 * ボタンも、スクロールも、アプリのメニューも動かさない。
 * Esc、Tab、欄の外への移動、窓が後ろに回ることで、自分から止まる。
 */
export function recordKeys({
  onNeedsModifier,
  onStop,
}: {
  onNeedsModifier: () => void;
  onStop: () => void;
}) {
  const controller = new AbortController();
  const { signal } = controller;
  let state: "waiting" | "listening" | "recorded" = "waiting";
  let recordedCode = "";
  let finish!: (accelerator: string | null) => void;
  let release!: () => void;
  const shortcut = new Promise<string | null>((resolve) => (finish = resolve));
  const released = new Promise<void>((resolve) => (release = resolve));

  const stop = () => controller.abort();

  const onKeyDown = (event: KeyboardEvent) => {
    const plain = !event.ctrlKey && !event.altKey && !event.metaKey;
    if (plain && event.code === "Tab") {
      stop();
      return;
    }
    event.preventDefault();
    if (event.repeat || state === "recorded") return;
    if (plain && event.code === "Escape") {
      stop();
      return;
    }
    if (state === "waiting") return;
    const read = readShortcut(event);
    if (!read) return;
    if ("error" in read) {
      onNeedsModifier();
    } else {
      state = "recorded";
      recordedCode = event.code;
      finish(read.accelerator);
    }
  };

  const onKeyUp = (event: KeyboardEvent) => {
    event.preventDefault();
    if (state !== "recorded") return;
    // Mac では、Command を押している間に離したキーの keyup が届かない。修飾キーがなくなったことでも見る
    const combined = event.ctrlKey || event.altKey || event.metaKey;
    if (event.code === recordedCode || !combined) release();
  };

  // capture なので、欄がフォーカスを失ったときも、窓が失ったときも届く
  const options = { capture: true, signal };
  window.addEventListener("keydown", onKeyDown, options);
  window.addEventListener("keyup", onKeyUp, options);
  window.addEventListener("blur", stop, options);
  signal.addEventListener("abort", () => {
    finish(null);
    release();
    onStop();
  });

  return {
    stop,
    /** キーの記録を始める。それまでのキーは捨てる。もう止まっていれば false */
    listen: () => {
      if (signal.aborted) return false;
      state = "listening";
      return true;
    },
    /** まだ記録しておらず、止まってもいない */
    isOpen: () => !signal.aborted && state !== "recorded",
    isStopped: () => signal.aborted,
    /** 記録した組み合わせ。その前に止まれば null */
    shortcut,
    /** 記録した組み合わせが離されたか、止まった */
    released,
  };
}
