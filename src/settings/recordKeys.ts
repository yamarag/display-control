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
  let state: "waiting" | "listening" | "recorded" | "finished" = "waiting";
  /** 記録したキー。離されたら null */
  let held: string | null = null;
  let answer!: (accelerator: string | null) => void;
  let release!: () => void;
  const shortcut = new Promise<string | null>((resolve) => (answer = resolve));
  const released = new Promise<void>((resolve) => (release = resolve));

  const stop = () => controller.abort();

  const onKeyDown = (event: KeyboardEvent) => {
    if (state === "finished") {
      if (event.repeat && event.code === held) event.preventDefault();
      else stop();
      return;
    }
    const plain = !event.ctrlKey && !event.altKey && !event.metaKey;
    if (plain && event.code === "Tab" && !event.repeat) {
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
      held = event.code;
      answer(read.accelerator);
    }
  };

  const onKeyUp = (event: KeyboardEvent) => {
    event.preventDefault();
    if (state === "waiting" || state === "listening") return;
    if (event.code === held) held = null;
    // Mac では、Command を押している間に離したキーの keyup が届かない。修飾キーがなくなったことでも見る
    const combined = event.ctrlKey || event.altKey || event.metaKey;
    if (!held || !combined) release();
    if (!held && state === "finished") stop();
  };

  /**
   * 記録の仕事が終わったら呼ぶ。修飾キーだけが離れて、記録したキーがまだ押されていれば、
   * その繰り返しで欄を押したり、送ったりしないように、繰り返しだけを受け取り続ける。
   */
  const finish = () => {
    state = "finished";
    if (!held) stop();
  };

  // capture なので、欄がフォーカスを失ったときも、窓が失ったときも届く
  const options = { capture: true, signal };
  window.addEventListener("keydown", onKeyDown, options);
  window.addEventListener("keyup", onKeyUp, options);
  window.addEventListener("blur", stop, options);
  signal.addEventListener("abort", () => {
    answer(null);
    release();
    onStop();
  });

  return {
    stop,
    finish,
    /** キーの記録を始める。それまでのキーは捨てる。もう止まっていれば false */
    listen: () => {
      if (signal.aborted) return false;
      state = "listening";
      return true;
    },
    /** まだ記録しておらず、止まってもいない */
    isOpen: () => !signal.aborted && (state === "waiting" || state === "listening"),
    isStopped: () => signal.aborted,
    /** 記録した組み合わせ。その前に止まれば null */
    shortcut,
    /** 記録した組み合わせが離されたか、止まった */
    released,
  };
}
