import { useCallback, useEffect, useRef, useState } from "react";
import type { Backend, MonitorInfo, SwitchError } from "./backend";

interface Found {
  monitors: MonitorInfo[];
  /** 1台も出せない理由 */
  problem: Extract<SwitchError, "monitorNotFound" | "unsupported"> | null;
}

/**
 * つながっているモニター。窓が開くたびに調べ直し、調べている間は前の結果を残す。
 * 最初の結果が届くまで `found` は null。
 */
export function useConnectedMonitors(backend: Backend) {
  const [found, setFound] = useState<Found | null>(null);
  const latest = useRef(0);

  const search = useCallback(() => {
    const id = ++latest.current;
    const finish = (result: Found) => {
      if (id === latest.current) setFound(result);
    };
    backend.connectedMonitors().then(
      (monitors) => finish({ monitors, problem: monitors.length > 0 ? null : "monitorNotFound" }),
      (error: unknown) =>
        finish({
          monitors: [],
          problem: error === "unsupported" ? "unsupported" : "monitorNotFound",
        }),
    );
  }, [backend]);

  useEffect(() => {
    search();
    return backend.onWindowOpened(search);
  }, [backend, search]);

  return { found, search };
}
