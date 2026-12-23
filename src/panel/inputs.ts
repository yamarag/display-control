import type { MonitorInfo } from "@/lib/backend";

/** 1台の入力の並びが受け取るもの。並べ方は OS ごとに違う */
export interface MonitorInputsProps {
  monitor: MonitorInfo;
  /** 2台以上あるので、機種の名前を出す */
  named: boolean;
  litTarget: string | null;
  shortcutOf: (target: string) => string | null;
  onPress: (target: string) => void;
}
