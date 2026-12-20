import { act, fireEvent, render, screen, within } from "@testing-library/react";
import type { MonitorInfo, ShortcutError, ShortcutState } from "@/lib/backend";
import type { Platform } from "@/lib/platform";
import { deferred, fakeBackend, monitor } from "@/test/fakeBackend";
import { Settings } from "./Settings";

const lg = monitor("lg", "45GX950A-B", ["USB-C", "DisplayPort", "HDMI 1", "HDMI 2"]);
const eizo = monitor("eizo", "EV2785", ["USB-C", "DisplayPort", "HDMI 1", "HDMI 2"]);

const PROMPT = "キーを押してください";
const SHARED = "もう1台のモニターと同じです。両方つないでいる間は使えません";
const IN_USE = "ほかのアプリが使っているため、登録できません";
const NEEDS_MODIFIER = "Control・Option・Command のどれかと組み合わせてください";
const DUPLICATE = "このモニターのほかの入力で使っています";

/** どの入力にも、上から順に Control+Alt+数字 */
const defaults = (...monitors: MonitorInfo[]): ShortcutState[] =>
  monitors.flatMap(({ inputs }) =>
    inputs.map(({ target }, i) => ({
      target,
      accelerator: `Control+Alt+Digit${i + 1}`,
      error: null,
    })),
  );

const withState = (states: ShortcutState[], changed: Partial<ShortcutState>) =>
  states.map((state) => (state.target === changed.target ? { ...state, ...changed } : state));

async function renderSettings({
  monitors = [lg],
  shortcuts = defaults(lg, eizo),
  platform = "mac" as Platform,
} = {}) {
  const fake = fakeBackend(monitors, shortcuts);
  const { backend } = fake;
  const view = render(<Settings backend={backend} platform={platform} />);
  await act(async () => {});
  backend.getShortcuts.mockClear();
  /** 止める・戻す・変えるを、頼んだ順に */
  const requests = () => {
    const ordered = (mock: { mock: { invocationCallOrder: number[] } }, names: string[]) =>
      names.map((name, i) => ({ name, order: mock.mock.invocationCallOrder[i] }));
    return [
      ...ordered(
        backend.setShortcutsPaused,
        backend.setShortcutsPaused.mock.calls.map(([paused]) => (paused ? "pause" : "resume")),
      ),
      ...ordered(
        backend.setShortcut,
        backend.setShortcut.mock.calls.map(([target, value]) => `${target}=${value}`),
      ),
    ]
      .sort((a, b) => a.order - b.order)
      .map(({ name }) => name);
  };
  return { ...fake, ...view, requests };
}

const field = (name: string, model = lg.name) =>
  screen.getByRole("button", { name: `${model} ${name}` });
const clearButton = (name: string, model = lg.name) =>
  screen.getByRole("button", { name: `${model} ${name} のショートカットを消す` });
const row = (name: string, model = lg.name) => field(name, model).closest("li")!;
const recordingFields = () =>
  screen.getAllByRole("button").filter((element) => element.textContent === PROMPT);

const click = (element: Element) => act(async () => void fireEvent.click(element));
const keyDown = (code: string, init: KeyboardEventInit = {}) =>
  act(async () => void fireEvent.keyDown(document.activeElement!, { code, ...init }));
const keyUp = (code: string, init: KeyboardEventInit = {}) =>
  act(async () => void fireEvent.keyUp(document.activeElement!, { code, ...init }));
const press = async (code: string, init?: KeyboardEventInit) => {
  await keyDown(code, init);
  await keyUp(code);
};
const ctrlAlt = { ctrlKey: true, altKey: true };

describe("並べ方", () => {
  it("つながっている機種だけを、1台でも見出しを付けて並べる", async () => {
    const { backend, sendWindowOpened } = await renderSettings({ monitors: [lg] });
    expect(screen.getAllByRole("heading").map((heading) => heading.textContent)).toEqual([lg.name]);
    const rows = () => within(screen.getByRole("list", { name: lg.name })).getAllByRole("listitem");
    expect(rows().map((item) => item.textContent)).toEqual([
      "USB-C⌃⌥1消す",
      "DisplayPort⌃⌥2消す",
      "HDMI 1⌃⌥3消す",
      "HDMI 2⌃⌥4消す",
    ]);

    backend.connectedMonitors.mockResolvedValueOnce([lg, eizo]);
    await act(async () => sendWindowOpened());
    expect(screen.getAllByRole("heading").map((heading) => heading.textContent)).toEqual([
      lg.name,
      eizo.name,
    ]);
    expect(field("HDMI 2", eizo.name)).toBeInTheDocument();
  });

  it("Windows では、その書き方で出す", async () => {
    await renderSettings({ platform: "windows" });
    expect(field("USB-C")).toHaveTextContent("Ctrl+Alt+1");
  });

  it("決めていない入力は空の欄にし、「消す」を出さない", async () => {
    await renderSettings({
      shortcuts: withState(defaults(lg), { target: "lg/USB-C", accelerator: null }),
    });
    expect(field("USB-C")).toHaveTextContent(/^$/);
    expect(
      screen.queryByRole("button", { name: `${lg.name} USB-C のショートカットを消す` }),
    ).not.toBeInTheDocument();
  });

  it.each([
    ["monitorNotFound", "対応しているモニターが見つかりません。つないでいるか確かめてください", 1],
    ["unsupported", "この PC からの切り替えには、まだ対応していません", 0],
  ])("%s なら、パネルと同じ案内を出し、もう一度探せる", async (error, message, notes) => {
    const { backend, sendWindowOpened } = await renderSettings();
    backend.connectedMonitors.mockRejectedValueOnce(error);
    await act(async () => sendWindowOpened());
    expect(screen.getByText(message)).toHaveRole("status");
    expect(
      screen.queryAllByText(
        "EV2785 は、モニターの USB-C の口につないだ PC からだけ切り替えられます",
      ),
    ).toHaveLength(notes);

    await click(screen.getByRole("button", { name: "もう一度探す" }));
    expect(field("USB-C")).toBeInTheDocument();
    expect(screen.queryByText(message)).not.toBeInTheDocument();
  });
});

describe("使えない組み合わせ", () => {
  it("つながっている2台で同じなら、両方の欄の下で伝える", async () => {
    await renderSettings({
      monitors: [lg, eizo],
      shortcuts: withState(defaults(lg, eizo), {
        target: "eizo/HDMI 2",
        accelerator: "Super+Digit9",
      }),
    });
    for (const { name } of [lg, eizo]) {
      expect(row("USB-C", name)).toHaveTextContent(SHARED);
      expect(field("USB-C", name)).toHaveAccessibleDescription(`⌃⌥1 ${SHARED}`);
      expect(row("HDMI 2", name)).not.toHaveTextContent(SHARED);
    }
  });

  it("つながっていない機種と同じでも、何も出さない", async () => {
    await renderSettings({ monitors: [lg] });
    expect(screen.queryByText(SHARED)).not.toBeInTheDocument();
  });

  it("ほかのアプリと重なっていれば、開いたときから伝える。もう1台との重なりより先に出す", async () => {
    await renderSettings({
      monitors: [lg, eizo],
      shortcuts: withState(defaults(lg, eizo), { target: "lg/USB-C", error: "inUse" }),
    });
    expect(row("USB-C")).toHaveTextContent(IN_USE);
    expect(row("USB-C")).not.toHaveTextContent(SHARED);
    expect(row("USB-C", eizo.name)).toHaveTextContent(SHARED);
  });
});

describe("記録", () => {
  it("止まってから案内を出し、押した組み合わせに変えて、元に戻す", async () => {
    const { backend, requests } = await renderSettings();
    const pause = deferred<void>();
    backend.setShortcutsPaused.mockReturnValueOnce(pause.promise);
    await click(field("USB-C"));
    expect(requests()).toEqual(["pause"]);
    expect(recordingFields()).toEqual([]);

    await act(async () => pause.resolve());
    expect(recordingFields()).toEqual([field("USB-C")]);
    expect(field("USB-C")).toHaveFocus();
    expect(screen.getAllByRole("status").map((status) => status.textContent)).toContain(PROMPT);

    await press("KeyU", { metaKey: true });
    expect(field("USB-C")).toHaveTextContent("⌘U");
    expect(screen.queryByText(PROMPT)).not.toBeInTheDocument();
    expect(requests()).toEqual(["pause", "lg/USB-C=Super+KeyU", "resume"]);
  });

  it("修飾キーだけと、押しっぱなしの繰り返しでは終わらない", async () => {
    const { backend } = await renderSettings();
    await click(field("USB-C"));
    await press("ControlLeft", { ctrlKey: true });
    await keyDown("Digit9", { ...ctrlAlt, repeat: true });
    expect(recordingFields()).toEqual([field("USB-C")]);
    expect(backend.setShortcut).not.toHaveBeenCalled();
  });

  it("記録したキーを離すまで戻さない（繰り返しで、記録したばかりのショートカットが効かないように）", async () => {
    const { requests } = await renderSettings();
    await click(field("USB-C"));
    await keyDown("Digit9", ctrlAlt);
    await keyDown("Digit9", { ...ctrlAlt, repeat: true });
    expect(field("USB-C")).toHaveTextContent("⌃⌥9");
    expect(requests()).toEqual(["pause", "lg/USB-C=Control+Alt+Digit9"]);
    await keyUp("Digit9");
    expect(requests().at(-1)).toBe("resume");
  });

  it("修飾キーを先に離したときは、ほかの修飾キーが残っている間は戻さない", async () => {
    const { requests } = await renderSettings();
    await click(field("USB-C"));
    await keyDown("KeyU", { metaKey: true, ctrlKey: true });
    await keyUp("ControlLeft", { metaKey: true });
    expect(requests().at(-1)).not.toBe("resume");
    // Mac では、Command を押している間の keyup が届かない
    await keyUp("MetaLeft");
    expect(requests().at(-1)).toBe("resume");
  });

  it("キーを離す前に窓が後ろに回っても戻す", async () => {
    const { requests } = await renderSettings();
    await click(field("USB-C"));
    await keyDown("Digit9", ctrlAlt);
    await act(async () => void fireEvent.blur(window));
    expect(requests().at(-1)).toBe("resume");
  });

  it.each<[string, KeyboardEventInit]>([
    ["KeyQ", { metaKey: true }],
    ["KeyW", { metaKey: true }],
    ["Space", {}],
    ["Enter", {}],
    ["ArrowDown", {}],
    ["Tab", { ctrlKey: true }],
    ["Escape", {}],
  ])("記録中の %s は、ほかの動きをしない。記録していなければそのまま通す", async (code, init) => {
    await renderSettings();
    const send = () => {
      let passed!: boolean;
      act(() => void (passed = fireEvent.keyDown(field("USB-C"), { code, ...init })));
      return passed;
    };
    expect(send()).toBe(true);
    await click(field("USB-C"));
    expect(send()).toBe(false);
    await act(async () => {});
  });

  it.each([{}, { shiftKey: true }])("Tab %o は通して、記録をやめる", async (init) => {
    const { requests } = await renderSettings();
    await click(field("USB-C"));
    let passed!: boolean;
    await act(
      async () => void (passed = fireEvent.keyDown(field("USB-C"), { code: "Tab", ...init })),
    );
    expect(passed).toBe(true);
    expect(recordingFields()).toEqual([]);
    expect(requests()).toEqual(["pause", "resume"]);
  });

  it.each<[string, (fake: Awaited<ReturnType<typeof renderSettings>>) => void]>([
    ["Esc", () => fireEvent.keyDown(field("USB-C"), { code: "Escape" })],
    ["欄の外への移動", () => field("USB-C").blur()],
    ["窓が後ろに回る", () => fireEvent.blur(window)],
    ["窓を開き直す", ({ sendWindowOpened }) => sendWindowOpened()],
  ])("%s では、何も変えずに戻す", async (_, leave) => {
    const fake = await renderSettings();
    await click(field("USB-C"));
    await act(async () => leave(fake));
    expect(recordingFields()).toEqual([]);
    expect(field("USB-C")).toHaveTextContent("⌃⌥1");
    expect(fake.requests()).toEqual(["pause", "resume"]);
    await press("Digit9", ctrlAlt);
    expect(fake.backend.setShortcut).not.toHaveBeenCalled();
  });

  it("画面が消えたら戻し、イベントとキーを受け取るのをやめる", async () => {
    const { requests, unmount, listenerCount } = await renderSettings();
    await click(field("USB-C"));
    await act(async () => unmount());
    expect(requests()).toEqual(["pause", "resume"]);
    expect(listenerCount()).toBe(0);
    expect(fireEvent.keyDown(document.body, { code: "Space" })).toBe(true);
  });

  it("窓が前に出ていなくて止められなければ、元の表示のままにする", async () => {
    const { backend, requests } = await renderSettings();
    backend.setShortcutsPaused.mockRejectedValueOnce("notFocused");
    await click(field("USB-C"));
    expect(recordingFields()).toEqual([]);
    expect(field("USB-C")).toHaveTextContent("⌃⌥1");
    expect(requests()).toEqual(["pause"]);

    await click(field("USB-C"));
    expect(recordingFields()).toEqual([field("USB-C")]);
  });
});

describe("順番の入れ替わり", () => {
  it.each<[string, (fake: Awaited<ReturnType<typeof renderSettings>>) => void]>([
    ["Esc", () => fireEvent.keyDown(field("USB-C"), { code: "Escape" })],
    ["欄の外への移動", () => field("USB-C").blur()],
    ["窓が後ろに回る", () => fireEvent.blur(window)],
    ["画面が消える", ({ unmount }) => unmount()],
  ])("止まる前の「%s」でも、止まった後に戻し、記録を始めない", async (_, leave) => {
    const fake = await renderSettings();
    const pause = deferred<void>();
    fake.backend.setShortcutsPaused.mockReturnValueOnce(pause.promise);
    await click(field("USB-C"));
    await act(async () => leave(fake));
    expect(fake.requests()).toEqual(["pause"]);
    await act(async () => pause.resolve());
    expect(fake.requests()).toEqual(["pause", "resume"]);
    expect(screen.queryByText(PROMPT)).not.toBeInTheDocument();
  });

  it("止まる前にほかの欄を押したら、戻して止め直してから、後の欄だけを記録する", async () => {
    const { backend, requests } = await renderSettings();
    const [pause, resume] = [deferred<void>(), deferred<void>()];
    backend.setShortcutsPaused.mockReturnValueOnce(pause.promise);
    backend.setShortcutsPaused.mockReturnValueOnce(resume.promise);
    await click(field("USB-C"));
    await click(field("DisplayPort"));
    await click(field("HDMI 1"));
    await act(async () => pause.resolve());
    expect(requests()).toEqual(["pause", "resume"]);
    expect(recordingFields()).toEqual([]);
    await act(async () => resume.resolve());
    expect(requests()).toEqual(["pause", "resume", "pause"]);
    expect(recordingFields()).toEqual([field("HDMI 1")]);

    await press("Digit9", ctrlAlt);
    expect(requests().slice(3)).toEqual(["lg/HDMI 1=Control+Alt+Digit9", "resume"]);
  });

  it("記録中にほかの欄を押したら、記録を移す", async () => {
    const { requests } = await renderSettings();
    await click(field("USB-C"));
    await click(field("DisplayPort"));
    expect(recordingFields()).toEqual([field("DisplayPort")]);
    expect(requests()).toEqual(["pause", "resume", "pause"]);
  });

  it("止められなかった欄の後でも、次の欄を記録できる", async () => {
    const { backend, requests } = await renderSettings();
    const pause = deferred<void>();
    backend.setShortcutsPaused.mockReturnValueOnce(pause.promise);
    await click(field("USB-C"));
    await click(field("DisplayPort"));
    await act(async () => pause.reject("notFocused"));
    expect(requests()).toEqual(["pause", "pause"]);
    expect(recordingFields()).toEqual([field("DisplayPort")]);
  });

  it("同じ欄を続けて押しても、記録は1回", async () => {
    const { requests } = await renderSettings();
    await click(field("USB-C"));
    await click(field("USB-C"));
    expect(recordingFields()).toEqual([field("USB-C")]);
    expect(requests()).toEqual(["pause"]);
  });

  it("保存を待つ間に離れても、保存が終わってから戻す", async () => {
    const { backend, requests } = await renderSettings();
    const save = deferred<void>();
    const setShortcut = backend.setShortcut.getMockImplementation()!;
    backend.setShortcut.mockImplementationOnce(async (...change) => {
      await save.promise;
      return setShortcut(...change);
    });
    await click(field("USB-C"));
    await press("Digit9", ctrlAlt);
    await press("Digit8", ctrlAlt);
    await act(async () => void fireEvent.blur(window));
    expect(recordingFields()).toEqual([]);
    expect(requests()).toEqual(["pause", "lg/USB-C=Control+Alt+Digit9"]);
    await act(async () => save.resolve());
    expect(field("USB-C")).toHaveTextContent("⌃⌥9");
    expect(requests().at(-1)).toBe("resume");
  });

  it("戻すのに失敗しても、次の欄を記録できる", async () => {
    const error = vi.spyOn(console, "error").mockImplementation(() => {});
    const { backend } = await renderSettings();
    await click(field("USB-C"));
    backend.setShortcutsPaused.mockRejectedValueOnce("失敗");
    await click(field("DisplayPort"));
    expect(recordingFields()).toEqual([field("DisplayPort")]);
    expect(error).toHaveBeenCalledWith("失敗");
    error.mockRestore();
  });
});

describe("失敗の文言", () => {
  it.each<[unknown, string]>([
    ["duplicate", DUPLICATE],
    ["inUse", IN_USE],
    ["invalid", "この組み合わせは使えません"],
    ["saveFailed", "設定を保存できませんでした"],
    ["needsModifier", NEEDS_MODIFIER],
    ["知らない失敗", "設定を保存できませんでした"],
  ])("%s なら、その欄の下に出し、前の組み合わせを残す", async (error, message) => {
    const { backend, requests } = await renderSettings();
    backend.setShortcut.mockRejectedValueOnce(error);
    await click(field("USB-C"));
    await press("Digit2", ctrlAlt);
    expect(field("USB-C")).toHaveTextContent("⌃⌥1");
    expect(within(row("USB-C")).getByRole("status")).toHaveTextContent(message);
    expect(field("USB-C")).toHaveAccessibleDescription(`⌃⌥1 ${message}`);
    expect(screen.getAllByText(message)).toHaveLength(1);
    expect(requests().at(-1)).toBe("resume");
  });

  it.each<[Platform, string]>([
    ["mac", NEEDS_MODIFIER],
    ["windows", "Ctrl・Alt・Win のどれかと組み合わせてください"],
  ])("%s で修飾キーが足りなければ、そう伝えて記録を続ける", async (platform, message) => {
    const { backend } = await renderSettings({ platform });
    await click(field("USB-C"));
    await press("KeyA", { shiftKey: true });
    expect(row("USB-C")).toHaveTextContent(message);
    expect(recordingFields()).toEqual([field("USB-C")]);
    expect(backend.setShortcut).not.toHaveBeenCalled();

    await press("KeyA", ctrlAlt);
    expect(backend.setShortcut).toHaveBeenCalledExactlyOnceWith("lg/USB-C", "Control+Alt+KeyA");
    expect(row("USB-C")).not.toHaveTextContent(message);
  });

  const fail = async (error: ShortcutError) => {
    const fake = await renderSettings();
    fake.backend.setShortcut.mockRejectedValueOnce(error);
    await click(field("USB-C"));
    await press("Digit2", ctrlAlt);
    expect(screen.getByText(DUPLICATE)).toBeInTheDocument();
    return fake;
  };

  it("ほかの欄を記録しても残り、その欄を記録し直すと消える", async () => {
    await fail("duplicate");
    await click(field("HDMI 1"));
    expect(row("USB-C")).toHaveTextContent(DUPLICATE);
    await click(field("USB-C"));
    expect(screen.queryByText(DUPLICATE)).not.toBeInTheDocument();
  });

  it("その欄を消すと消える", async () => {
    await fail("duplicate");
    await click(clearButton("USB-C"));
    expect(screen.queryByText(DUPLICATE)).not.toBeInTheDocument();
  });

  it("窓を開き直すと消える", async () => {
    const { sendWindowOpened } = await fail("duplicate");
    await act(async () => sendWindowOpened());
    expect(screen.queryByText(DUPLICATE)).not.toBeInTheDocument();
  });

  it("記録している間は、その欄の前の組み合わせについての文言を出さない", async () => {
    await renderSettings({
      shortcuts: withState(defaults(lg), { target: "lg/USB-C", error: "inUse" }),
    });
    await click(field("USB-C"));
    expect(screen.queryByText(IN_USE)).not.toBeInTheDocument();
    await press("Escape");
    expect(row("USB-C")).toHaveTextContent(IN_USE);
  });
});

describe("止めている間の状態", () => {
  // Rust は、止めている間の状態に inUse を入れない
  it("ほかの欄の inUse を消さず、戻した後の本当の状態に合わせる", async () => {
    const { backend, sendShortcutsChanged } = await renderSettings({
      shortcuts: withState(defaults(lg), { target: "lg/HDMI 1", error: "inUse" }),
    });
    const whilePaused = withState(defaults(lg), {
      target: "lg/USB-C",
      accelerator: "Control+Alt+Digit9",
    });
    backend.setShortcut.mockResolvedValueOnce(whilePaused);
    await click(field("USB-C"));
    await keyDown("Digit9", ctrlAlt);
    act(() => sendShortcutsChanged(whilePaused));
    expect(field("USB-C")).toHaveTextContent("⌃⌥9");
    expect(row("HDMI 1")).toHaveTextContent(IN_USE);

    const resumed = withState(whilePaused, { target: "lg/HDMI 2", error: "inUse" });
    backend.getShortcuts.mockResolvedValueOnce(resumed);
    await keyUp("Digit9");
    expect(row("HDMI 1")).not.toHaveTextContent(IN_USE);
    expect(row("HDMI 2")).toHaveTextContent(IN_USE);
  });

  it("組み合わせを変えた欄には、前の inUse を残さない", async () => {
    const { sendShortcutsChanged } = await renderSettings({
      shortcuts: withState(defaults(lg), { target: "lg/HDMI 1", error: "inUse" }),
    });
    await click(field("USB-C"));
    act(() =>
      sendShortcutsChanged(
        withState(defaults(lg), { target: "lg/HDMI 1", accelerator: "Super+KeyU" }),
      ),
    );
    expect(row("HDMI 1")).not.toHaveTextContent(IN_USE);
  });
});

describe("消す", () => {
  it("組み合わせをなくし、欄を選んだままにする", async () => {
    const { requests } = await renderSettings();
    clearButton("DisplayPort").focus();
    await click(clearButton("DisplayPort"));
    expect(requests()).toEqual(["lg/DisplayPort=null"]);
    expect(field("DisplayPort")).toHaveTextContent(/^$/);
    expect(field("DisplayPort")).toHaveFocus();
    expect(recordingFields()).toEqual([]);
  });

  it("保存できなければ、組み合わせを残してそう伝える", async () => {
    const { backend } = await renderSettings();
    backend.setShortcut.mockRejectedValueOnce("saveFailed");
    await click(clearButton("DisplayPort"));
    expect(row("DisplayPort")).toHaveTextContent("設定を保存できませんでした");
    expect(field("DisplayPort")).toHaveTextContent("⌃⌥2");
  });

  it("記録中に押したら、記録をやめて戻してから消す", async () => {
    const { requests } = await renderSettings();
    await click(field("USB-C"));
    await click(clearButton("USB-C"));
    expect(requests()).toEqual(["pause", "resume", "lg/USB-C=null"]);
    expect(recordingFields()).toEqual([]);
  });
});
