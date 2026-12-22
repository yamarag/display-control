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

it("設定の窓のいちばん下に、版の番号を出す", async () => {
  const { backend } = fakeBackend();
  render(<App view="settings" backend={backend} platform="mac" />);
  await act(async () => {});
  const settings = screen.getByRole("main", { name: "ショートカットの設定" });
  expect(settings).toHaveTextContent(/バージョン 0\.1\.0更新を確かめる$/);
});
