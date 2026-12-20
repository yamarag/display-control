import type { MonitorInput } from "@/lib/backend";

const shapes: Record<MonitorInput["connector"], React.ReactNode> = {
  usbC: <rect x="1" y="1" width="32" height="14" rx="7" />,
  displayPort: <path d="M1 1h32v8l-6 6H1z" />,
  hdmi: <path d="M1 1h32v8l-4 6H5l-4-6z" />,
};

/** 差し込み口の形。線の色は文字の色に合わせる。名前を必ず横に書くので、読み上げない */
export function ConnectorIcon({
  connector,
  className,
}: {
  connector: MonitorInput["connector"];
  className?: string;
}) {
  return (
    <svg
      width="30"
      height="14"
      viewBox="0 0 34 16"
      fill="none"
      stroke="currentColor"
      strokeWidth="2"
      aria-hidden="true"
      className={className}
    >
      {shapes[connector]}
    </svg>
  );
}
