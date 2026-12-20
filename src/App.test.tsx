import { act, render, screen } from "@testing-library/react";
import App from "./App";
import { fakeBackend } from "./test/fakeBackend";

it("窓の名前に合う画面を出す", async () => {
  const { backend } = fakeBackend();
  const { rerender } = render(<App view="panel" backend={backend} platform="mac" />);
  await act(async () => {});
  expect(screen.getByRole("main", { name: "入力を切り替える" })).toBeInTheDocument();
  rerender(<App view="settings" backend={backend} platform="mac" />);
  await act(async () => {});
  expect(screen.getByRole("main", { name: "ショートカットの設定" })).toBeInTheDocument();
});
