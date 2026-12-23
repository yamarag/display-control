import { act, fireEvent, render, screen } from "@testing-library/react";
import type { UpdateState } from "@/lib/backend";
import type { Platform } from "@/lib/platform";
import { fakeBackend, monitor } from "@/test/fakeBackend";
import { Panel } from "./Panel";

/** 開いた時点の更新の状態を決めて、パネルを出す */
async function openPanel(update: Partial<UpdateState> = {}, platform: Platform = "mac") {
  const fake = fakeBackend([monitor("lg", "45GX950A-B", ["USB-C", "DisplayPort"])]);
  fake.sendUpdate(update);
  render(<Panel backend={fake.backend} platform={platform} />);
  await act(async () => {});
  return fake;
}

const button = (name: string) => screen.getByRole("button", { name });
const row = () => screen.queryByRole("group", { name: "アプリの更新" });

it("新しい版がなければ、何も出さない", async () => {
  await openPanel();
  expect(row()).not.toBeInTheDocument();
});

it.each([
  { platform: "mac", settings: "ショートカットを設定…" },
  { platform: "windows", settings: "設定" },
] as const)("新しい版があれば、いちばん下に出す（$platform）", async ({ platform, settings }) => {
  await openPanel({ newVersion: "0.2.0" }, platform);
  expect(row()).toHaveTextContent("新しい版 0.2.0");
  const names = screen
    .getAllByRole("button")
    .map((element) => element.getAttribute("aria-label") ?? element.textContent);
  expect(names).toEqual(["USB-C", "DisplayPort", settings, "あとで", "更新する"]);
});

it("「あとで」を押すと頼み、消えた後は開き直しても出さない", async () => {
  const { backend, sendUpdate, sendWindowOpened } = await openPanel({ newVersion: "0.2.0" });
  fireEvent.click(button("あとで"));
  expect(backend.dismissUpdate).toHaveBeenCalledOnce();
  act(() => sendUpdate({ dismissed: true }));
  expect(row()).not.toBeInTheDocument();
  await act(async () => sendWindowOpened());
  expect(row()).not.toBeInTheDocument();
});

it("「更新する」を押すと頼み、更新している間はボタンを出さない", async () => {
  const { backend, sendUpdate } = await openPanel({ newVersion: "0.2.0" });
  fireEvent.click(button("更新する"));
  expect(backend.installUpdate).toHaveBeenCalledOnce();
  act(() => sendUpdate({ phase: "installing" }));
  expect(row()).toHaveTextContent(/^更新しています…$/);
  // 入力の切り替えは、更新している間も使える
  fireEvent.click(button("USB-C"));
  expect(backend.switchInput).toHaveBeenCalledWith("lg/USB-C");
});

it("更新に失敗したら伝え、もう一度押せる", async () => {
  const { backend, sendUpdate } = await openPanel({ newVersion: "0.2.0" });
  act(() => sendUpdate({ problem: "installFailed" }));
  expect(row()).toHaveTextContent("更新できませんでした");
  fireEvent.click(button("もう一度"));
  expect(backend.installUpdate).toHaveBeenCalledOnce();
});

it("開いている間に見つかった版は、次に開くまで出さない", async () => {
  const { sendUpdate, sendWindowOpened } = await openPanel();
  act(() => sendUpdate({ newVersion: "0.2.0" }));
  expect(row()).not.toBeInTheDocument();
  await act(async () => sendWindowOpened());
  expect(row()).toHaveTextContent("新しい版 0.2.0");
});
