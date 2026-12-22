const base =
  "flex-none rounded-row px-2.5 py-1 text-xs/4 focus-visible:outline-2 focus-visible:outline-focus";

/** 文言の横に置く、小さなボタンの見た目 */
export const smallButton = {
  /** 勧める操作。となりの塗りと見分けられるように、選んだときの線は離して囲む */
  primary: `${base} bg-accent font-semibold text-on-accent focus-visible:outline-offset-2`,
  quiet: `${base} text-muted hover:text-text focus-visible:-outline-offset-2`,
};
