export type View = "panel" | "settings";

const titles: Record<View, string> = {
  panel: "入力を切り替える",
  settings: "ショートカットの設定",
};

export default function App({ view }: { view: View }) {
  return <main aria-label={titles[view]} />;
}
