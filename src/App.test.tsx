import { render, screen } from "@testing-library/react";
import App from "./App";

it("窓の名前に合う画面を出す", () => {
  const { rerender } = render(<App view="panel" />);
  expect(screen.getByRole("main", { name: "入力を切り替える" })).toBeInTheDocument();
  rerender(<App view="settings" />);
  expect(screen.getByRole("main", { name: "ショートカットの設定" })).toBeInTheDocument();
});
