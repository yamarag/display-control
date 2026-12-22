import type { MonitorInfo } from "@/lib/backend";

const COLUMN_WIDTH = 71;
const SIDE_PADDING = 18;
const MIN_WIDTH = 320;
const END_HEIGHT = 22;

/** 弧の上での高さ。両端がいちばん高く、真ん中が 0 */
export function arcHeight(index: number, count: number): number {
  if (count < 3) return 0;
  const fromCenter = (i: number) => Math.abs(i - (count - 1) / 2) ** 2;
  const lowest = fromCenter(Math.floor((count - 1) / 2));
  return (END_HEIGHT * (fromCenter(index) - lowest)) / (fromCenter(0) - lowest);
}

/** 入力がいちばん多い機種の弧が収まる、パネルの幅 */
export function arcPanelWidth(monitors: MonitorInfo[]): number {
  const columns = Math.max(0, ...monitors.map(({ inputs }) => inputs.length));
  return Math.max(MIN_WIDTH, columns * COLUMN_WIDTH + SIDE_PADDING * 2);
}
