/**
 * 窓の大きさを中身に合わせ続ける。画面に収まらない高さの分は、中身が `--screen-height` を上限にして、
 * 自分の中で送れるようにする。
 */
export function fitWindow(content: HTMLElement, setSize: (width: number, height: number) => void) {
  const fit = () => {
    content.style.setProperty("--screen-height", `${window.screen.availHeight}px`);
    setSize(content.offsetWidth, content.offsetHeight);
  };
  fit();
  new ResizeObserver(fit).observe(content);
  // 前と違う画面で開くことがある
  window.addEventListener("focus", fit);
}
