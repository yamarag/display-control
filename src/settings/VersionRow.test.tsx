import { act, fireEvent, render, screen } from "@testing-library/react";
import type { UpdateState } from "@/lib/backend";
import { deferred, fakeBackend } from "@/test/fakeBackend";
import { VersionRow } from "./VersionRow";

async function renderRow(update: Partial<UpdateState> = {}) {
  const fake = fakeBackend();
  fake.sendUpdate(update);
  render(<VersionRow backend={fake.backend} />);
  await act(async () => {});
  return fake;
}

const button = (name: string) => screen.getByRole("button", { name });
const status = () => screen.getByRole("status");

it("今の版の番号を出し、確かめる前は結果を出さない", async () => {
  await renderRow();
  expect(screen.getByText("バージョン 0.1.0")).toBeInTheDocument();
  expect(button("更新を確かめる")).toBeInTheDocument();
  expect(status()).toBeEmptyDOMElement();
});

it("更新を配っていない OS では、版の番号だけを出す", async () => {
  await renderRow({ delivered: false });
  expect(screen.getByText("バージョン 0.1.0")).toBeInTheDocument();
  expect(screen.queryByRole("button")).not.toBeInTheDocument();
  expect(status()).toBeEmptyDOMElement();
});

it("確かめて新しい版がなければ、最新だと伝える。開き直すと消える", async () => {
  const { backend, sendUpdate, sendWindowOpened } = await renderRow();
  const answer = deferred<void>();
  backend.checkForUpdate.mockReturnValue(answer.promise);
  fireEvent.click(button("更新を確かめる"));
  // 確かめ始めたと知らされる前に、最新だと言わない
  expect(status()).toBeEmptyDOMElement();

  act(() => sendUpdate({ phase: "checking" }));
  expect(status()).toHaveTextContent("確かめています…");
  expect(screen.queryByRole("button")).not.toBeInTheDocument();

  await act(async () => {
    sendUpdate({ phase: "idle" });
    answer.resolve();
  });
  expect(status()).toHaveTextContent("最新の版です");
  expect(button("更新を確かめる")).toBeInTheDocument();

  await act(async () => sendWindowOpened());
  expect(status()).toBeEmptyDOMElement();
});

it("確かめられなければ伝え、もう一度確かめられる", async () => {
  const { backend, sendUpdate } = await renderRow();
  fireEvent.click(button("更新を確かめる"));
  await act(async () => sendUpdate({ problem: "checkFailed" }));
  expect(status()).toHaveTextContent("確かめられませんでした");
  fireEvent.click(button("更新を確かめる"));
  expect(backend.checkForUpdate).toHaveBeenCalledTimes(2);
  await act(async () => {});
});

it("新しい版は、パネルで「あとで」を押した後も出し、更新できる", async () => {
  const { backend } = await renderRow({ newVersion: "0.2.0", dismissed: true });
  expect(status()).toHaveTextContent("新しい版 0.2.0");
  fireEvent.click(button("更新する"));
  expect(backend.installUpdate).toHaveBeenCalledOnce();
});

it("更新している間はボタンを出さず、失敗したら伝えて、もう一度押せる", async () => {
  const { backend, sendUpdate } = await renderRow({ newVersion: "0.2.0" });
  act(() => sendUpdate({ phase: "installing" }));
  expect(status()).toHaveTextContent("更新しています…");
  expect(screen.queryByRole("button")).not.toBeInTheDocument();

  act(() => sendUpdate({ phase: "idle", problem: "installFailed" }));
  expect(status()).toHaveTextContent("更新できませんでした");
  fireEvent.click(button("もう一度"));
  expect(backend.installUpdate).toHaveBeenCalledOnce();
});

it("読み取りの答えを待つ間に状態が変わったら、遅れて届いた古い答えで戻さない", async () => {
  const { backend, sendUpdate, sendWindowOpened } = await renderRow({
    newVersion: "0.2.0",
    phase: "installing",
  });
  const answer = deferred<UpdateState>();
  const old = await backend.getUpdateState();
  backend.getUpdateState.mockReturnValueOnce(answer.promise);
  act(() => sendWindowOpened());
  act(() => sendUpdate({ phase: "idle", problem: "installFailed" }));
  await act(async () => answer.resolve(old));

  expect(status()).toHaveTextContent("更新できませんでした");
  expect(button("もう一度")).toBeInTheDocument();
});
