/**
 * 窓の高さを中身に合わせ続ける。画面に収まらない分は、中身が `--screen-height` を上限にして、
 * 自分の中で送れるようにする。
 */
export function fitWindowHeight(content: HTMLElement, setHeight: (height: number) => void) {
  const fit = () => {
    content.style.setProperty("--screen-height", `${window.screen.availHeight}px`);
    setHeight(content.offsetHeight);
  };
  fit();
  new ResizeObserver(fit).observe(content);
  // 前と違う画面で開くことがある
  window.addEventListener("focus", fit);
}
