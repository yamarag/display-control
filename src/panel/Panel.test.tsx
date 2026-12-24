import { act, fireEvent, render, screen, within } from "@testing-library/react";
import type { MonitorInfo, ShortcutState, SwitchError } from "@/lib/backend";
import type { Platform } from "@/lib/platform";
import { deferred, fakeBackend, monitor } from "@/test/fakeBackend";
import { Panel } from "./Panel";

const four = monitor("four", "45GX950A-B", ["USB-C", "DisplayPort", "HDMI 1", "HDMI 2"]);
const six = monitor("six", "43UD79T-B", [
  "USB-C",
  "DisplayPort",
  "HDMI 1",
  "HDMI 2",
  "HDMI 3",
  "HDMI 4",
]);

const notFound = "対応しているモニターが見つかりません。つないでいるか確かめてください";
const unsupported = "この PC からの切り替えには、まだ対応していません";

describe.each<[Platform, string, string, string]>([
  ["mac", "⌃⌥", "⌘", "ショートカットを設定…"],
  ["windows", "Ctrl+Alt+", "Win+", "設定"],
])("%s", (platform, ctrlAlt, superKey, settingsName) => {
  /** 見える端子名。Windows は幅が狭いので、DisplayPort だけ縮める */
  const shown = (name: string) => (platform === "windows" && name === "DisplayPort" ? "DP" : name);

  async function renderPanel(monitors: MonitorInfo[] = [four], shortcuts: ShortcutState[] = []) {
    const fake = fakeBackend(monitors, shortcuts);
    const view = render(<Panel backend={fake.backend} platform={platform} />);
    await act(async () => {});
    return { ...fake, ...view };
  }

  const button = (name: string) => screen.getByRole("button", { name });
  const litButtons = () =>
    screen.getAllByRole("button").filter((element) => element.dataset.lit === "true");

  describe("並べ方", () => {
    it.each([four, six])("1台なら、$name の入力を表の順に並べ、名前は出さない", async (model) => {
      await renderPanel([model]);
      const names = within(screen.getByRole("list"))
        .getAllByRole("button")
        .map((element) => element.textContent);
      expect(names).toEqual(model.inputs.map((input) => shown(input.name)));
      expect(screen.queryByRole("heading")).not.toBeInTheDocument();
      expect(screen.queryByText(model.name)).not.toBeInTheDocument();
    });

    it("2台なら、機種の名前を見出しにして、それぞれの下に並べる", async () => {
      await renderPanel([four, six]);
      const headings = screen.getAllByRole("heading").map((element) => element.textContent);
      expect(headings).toEqual([four.name, six.name]);
      for (const model of [four, six]) {
        const list = screen.getByRole("list", { name: model.name });
        const names = within(list)
          .getAllByRole("button")
          .map((element) => element.textContent);
        expect(names).toEqual(model.inputs.map((input) => shown(input.name)));
      }
    });

    it("2台なら、同じ名前のボタンを、機種の名前と合わせて読み上げる", async () => {
      const { backend } = await renderPanel([four, six]);
      fireEvent.click(button("43UD79T-B USB-C"));
      expect(backend.switchInput).toHaveBeenCalledExactlyOnceWith("six/USB-C");
      expect(button("45GX950A-B USB-C")).toBeInTheDocument();
    });
  });

  describe("モニターを探す", () => {
    it("窓が開くたびに調べ直し、調べている間は前の並びを残す", async () => {
      const { backend, sendWindowOpened } = await renderPanel([four]);
      const search = deferred<MonitorInfo[]>();
      backend.connectedMonitors.mockReturnValueOnce(search.promise);
      await act(async () => sendWindowOpened());
      expect(backend.connectedMonitors).toHaveBeenCalledTimes(2);
      expect(button("HDMI 2")).toBeInTheDocument();

      await act(async () => search.resolve([six]));
      expect(button("HDMI 4")).toBeInTheDocument();
    });

    it("遅れて届いた前の結果は使わない", async () => {
      const { backend, sendWindowOpened } = await renderPanel([four]);
      const older = deferred<MonitorInfo[]>();
      const newer = deferred<MonitorInfo[]>();
      backend.connectedMonitors.mockReturnValueOnce(older.promise);
      backend.connectedMonitors.mockReturnValueOnce(newer.promise);
      await act(async () => {
        sendWindowOpened();
        sendWindowOpened();
      });
      await act(async () => newer.resolve([six]));
      await act(async () => older.resolve([]));
      expect(button("HDMI 4")).toBeInTheDocument();
    });

    it("最初の結果が届くまでは、見つからないとは出さない", () => {
      const { backend } = fakeBackend();
      backend.connectedMonitors.mockReturnValue(new Promise(() => {}));
      render(<Panel backend={backend} platform={platform} />);
      expect(screen.getByRole("status")).toBeEmptyDOMElement();
      expect(screen.queryByRole("button", { name: "もう一度探す" })).not.toBeInTheDocument();
    });

    it("1台もなければ案内を出し、もう一度探せる", async () => {
      const { backend } = await renderPanel([]);
      expect(screen.getByText(notFound)).toBeInTheDocument();
      expect(
        screen.getByText("EV2785 は、モニターの USB-C の口につないだ PC からだけ切り替えられます"),
      ).toBeInTheDocument();

      backend.connectedMonitors.mockResolvedValueOnce([four]);
      await act(async () => fireEvent.click(button("もう一度探す")));
      expect(button("USB-C")).toBeInTheDocument();
      expect(screen.queryByText(notFound)).not.toBeInTheDocument();
      expect(screen.queryByRole("button", { name: "もう一度探す" })).not.toBeInTheDocument();
    });

    it.each([
      ["unsupported", unsupported],
      ["sendFailed", notFound],
      ["知らない失敗", notFound],
    ])("調べるのに %s で失敗したら、合う案内を出す", async (error, message) => {
      const { backend, sendWindowOpened } = await renderPanel();
      backend.connectedMonitors.mockRejectedValueOnce(error);
      await act(async () => sendWindowOpened());
      expect(screen.getByRole("status")).toHaveTextContent(message);
      expect(button("もう一度探す")).toBeInTheDocument();
    });
  });

  describe("ショートカット", () => {
    it("決めてある入力にだけ添える。使えない組み合わせは出さない", async () => {
      await renderPanel(
        [four],
        [
          { target: "four/USB-C", accelerator: "Control+Alt+Digit1", error: null },
          { target: "four/DisplayPort", accelerator: null, error: null },
          { target: "four/HDMI 1", accelerator: "Control+Alt+Digit3", error: "inUse" },
        ],
      );
      const rows = screen.getAllByRole("listitem").map((element) => element.textContent);
      expect(rows).toEqual([`USB-C${ctrlAlt}1`, shown("DisplayPort"), "HDMI 1", "HDMI 2"]);
      expect(button("USB-C")).toHaveAccessibleDescription(`${ctrlAlt}1`);
      expect(button("DisplayPort")).not.toHaveAccessibleDescription();
    });

    it("設定で変わったら、すぐに変える", async () => {
      const { sendShortcutsChanged } = await renderPanel();
      act(() =>
        sendShortcutsChanged([{ target: "four/USB-C", accelerator: "Super+KeyU", error: null }]),
      );
      expect(screen.getByText(`${superKey}U`)).toBeInTheDocument();
    });

    it("最初の答えが、後から届いた変更を消さない", async () => {
      const fake = fakeBackend([four]);
      const first = deferred<ShortcutState[]>();
      fake.backend.getShortcuts.mockReturnValue(first.promise);
      render(<Panel backend={fake.backend} platform={platform} />);
      await act(async () =>
        fake.sendShortcutsChanged([
          { target: "four/USB-C", accelerator: "Super+KeyU", error: null },
        ]),
      );
      await act(async () => first.resolve([]));
      expect(screen.getByText(`${superKey}U`)).toBeInTheDocument();
    });
  });

  describe("切り替え", () => {
    afterEach(() => void vi.useRealTimers());

    it("押すと1回だけ送り、押しただけでは光らない", async () => {
      const { backend } = await renderPanel();
      await act(async () => fireEvent.click(button("DisplayPort")));
      expect(backend.switchInput).toHaveBeenCalledExactlyOnceWith("four/DisplayPort");
      expect(litButtons()).toEqual([]);
    });

    it("送れたら、その入力だけが900ミリ秒光る", async () => {
      const { sendSwitchResult } = await renderPanel();
      vi.useFakeTimers();
      act(() => sendSwitchResult({ target: "four/HDMI 1", error: null }));
      expect(litButtons()).toEqual([button("HDMI 1")]);
      act(() => vi.advanceTimersByTime(899));
      expect(litButtons()).toEqual([button("HDMI 1")]);
      act(() => vi.advanceTimersByTime(1));
      expect(litButtons()).toEqual([]);
    });

    it("続けて別の入力に送れたら、光を移して数え直す", async () => {
      const { sendSwitchResult } = await renderPanel();
      vi.useFakeTimers();
      act(() => sendSwitchResult({ target: "four/HDMI 1", error: null }));
      act(() => vi.advanceTimersByTime(500));
      act(() => sendSwitchResult({ target: "four/USB-C", error: null }));
      act(() => vi.advanceTimersByTime(899));
      expect(litButtons()).toEqual([button("USB-C")]);
      act(() => vi.advanceTimersByTime(1));
      expect(litButtons()).toEqual([]);
    });

    it.each<[SwitchError, string]>([
      ["monitorNotFound", notFound],
      [
        "sharedShortcut",
        "つながっている複数のモニターで、同じショートカットを使っています。設定で変えてください",
      ],
      ["sameModelTwice", "同じ機種が2台つながっているため、切り替えられません"],
      ["sendFailed", "切り替えの命令を送れませんでした"],
      [
        "notOnNvidia",
        "このつなぎ方では切り替えられません。NVIDIA のグラフィックスボードの端子につないでください",
      ],
      ["unsupported", unsupported],
    ])("%s の文言を出し、光らせず、次に送れたら消す", async (error, message) => {
      const { backend, sendSwitchResult } = await renderPanel();
      act(() => sendSwitchResult({ target: "four/USB-C", error }));
      expect(screen.getByRole("status")).toHaveTextContent(message);
      expect(litButtons()).toEqual([]);

      await act(async () => fireEvent.click(button("USB-C")));
      expect(backend.switchInput).toHaveBeenCalledOnce();
      expect(screen.getByRole("status")).toHaveTextContent(message);

      act(() => sendSwitchResult({ target: "four/USB-C", error: null }));
      expect(screen.getByRole("status")).toBeEmptyDOMElement();
    });

    it("入力が1つに決まらなかった失敗も、文言だけを出す", async () => {
      const { sendSwitchResult } = await renderPanel();
      act(() => sendSwitchResult({ target: null, error: "sharedShortcut" }));
      expect(screen.getByRole("status")).toHaveTextContent("同じショートカットを使っています");
      expect(litButtons()).toEqual([]);
    });

    it.each([
      ["monitorNotFound", notFound],
      ["知らない失敗", "切り替えの命令を送れませんでした"],
    ])("頼むのに %s で失敗したら、合う文言を出す", async (error, message) => {
      const { backend } = await renderPanel();
      backend.switchInput.mockRejectedValueOnce(error);
      await act(async () => fireEvent.click(button("USB-C")));
      expect(screen.getByRole("status")).toHaveTextContent(message);
    });

    it("開き直したら前の文言は消え、続けて届いた失敗は出る", async () => {
      const { sendWindowOpened, sendSwitchResult } = await renderPanel();
      act(() => sendSwitchResult({ target: "four/USB-C", error: "sendFailed" }));
      await act(async () => sendWindowOpened());
      expect(screen.getByRole("status")).toBeEmptyDOMElement();

      await act(async () => {
        sendWindowOpened();
        sendSwitchResult({ target: null, error: "sharedShortcut" });
      });
      expect(screen.getByRole("status")).toHaveTextContent("同じショートカットを使っています");
    });

    describe("押したときにモニターが見つからなかったら", () => {
      const gone = () => {
        const fake = fakeBackend([four]);
        return fake;
      };

      it.each(["イベント", "頼むのに失敗"])(
        "%s で届いたら、探し直して、いなければ「もう一度探す」を出す（文言は1つ）",
        async (via) => {
          const { backend, sendSwitchResult } = gone();
          render(<Panel backend={backend} platform={platform} />);
          await act(async () => {});
          expect(backend.connectedMonitors).toHaveBeenCalledTimes(1);

          backend.connectedMonitors.mockResolvedValueOnce([]);
          if (via === "イベント") {
            await act(async () =>
              sendSwitchResult({ target: "four/USB-C", error: "monitorNotFound" }),
            );
          } else {
            backend.switchInput.mockRejectedValueOnce("monitorNotFound");
            await act(async () => fireEvent.click(button("USB-C")));
          }
          expect(backend.connectedMonitors).toHaveBeenCalledTimes(2);
          expect(screen.getAllByText(notFound)).toHaveLength(1);
          expect(button("もう一度探す")).toBeInTheDocument();
          expect(screen.queryByRole("button", { name: "USB-C" })).not.toBeInTheDocument();
          expect(
            screen.getByText(
              "EV2785 は、モニターの USB-C の口につないだ PC からだけ切り替えられます",
            ),
          ).toBeInTheDocument();
        },
      );

      it("探し直して見つかったら、ボタンも文言も次の結果まで残し、もう探さない", async () => {
        const { backend, sendSwitchResult } = gone();
        render(<Panel backend={backend} platform={platform} />);
        await act(async () => {});
        await act(async () => sendSwitchResult({ target: "four/USB-C", error: "monitorNotFound" }));
        expect(backend.connectedMonitors).toHaveBeenCalledTimes(2);
        expect(button("USB-C")).toBeInTheDocument();
        expect(screen.getAllByText(notFound)).toHaveLength(1);
        expect(screen.queryByRole("button", { name: "もう一度探す" })).not.toBeInTheDocument();

        await act(async () => {});
        expect(backend.connectedMonitors).toHaveBeenCalledTimes(2);

        act(() => sendSwitchResult({ target: "four/USB-C", error: null }));
        expect(screen.getByRole("status")).toBeEmptyDOMElement();
      });

      it("ほかの失敗では探し直さない", async () => {
        const { backend, sendSwitchResult } = gone();
        render(<Panel backend={backend} platform={platform} />);
        await act(async () => {});
        await act(async () => sendSwitchResult({ target: "four/USB-C", error: "sendFailed" }));
        expect(backend.connectedMonitors).toHaveBeenCalledTimes(1);
      });
    });

    it("入力のボタンは、押しっぱなしのキーの繰り返しを受け付けない", async () => {
      const { backend } = await renderPanel();
      const usbC = button("USB-C");
      fireEvent.click(usbC);
      expect(backend.switchInput).toHaveBeenCalledOnce();
      // 最初の押下は止めない（ブラウザが click にする）。繰り返しだけ止めて click にさせない
      expect(fireEvent.keyDown(usbC, { key: "Enter" })).toBe(true);
      expect(fireEvent.keyDown(usbC, { key: "Enter", repeat: true })).toBe(false);
      expect(fireEvent.keyDown(usbC, { key: " ", repeat: true })).toBe(false);
      // Tab などは止めない
      expect(fireEvent.keyDown(usbC, { key: "Tab", repeat: true })).toBe(true);
    });

    it("1台もないときに見つからない失敗が届いても、同じ文言を2つ出さない", async () => {
      const { sendSwitchResult } = await renderPanel([]);
      act(() => sendSwitchResult({ target: null, error: "monitorNotFound" }));
      expect(screen.getAllByText(notFound)).toHaveLength(1);
    });
  });

  describe("窓", () => {
    it("Esc で閉じる", async () => {
      const { backend } = await renderPanel();
      fireEvent.keyDown(document.body, { key: "a" });
      expect(backend.hidePanel).not.toHaveBeenCalled();
      fireEvent.keyDown(document.body, { key: "Escape" });
      expect(backend.hidePanel).toHaveBeenCalledOnce();
    });

    it("設定への入り口で設定を開く", async () => {
      const { backend } = await renderPanel();
      fireEvent.click(button(settingsName));
      expect(backend.openSettings).toHaveBeenCalledOnce();
    });

    it("画面が消えたら、イベントとキーを受け取るのをやめる", async () => {
      const { backend, unmount, listenerCount } = await renderPanel();
      expect(listenerCount()).toBeGreaterThan(0);
      unmount();
      expect(listenerCount()).toBe(0);
      fireEvent.keyDown(document.body, { key: "Escape" });
      expect(backend.hidePanel).not.toHaveBeenCalled();
    });
  });

  // Mac の WebKit は、`word-break: keep-all` だと「。」の後でも折り返さず、窓からはみ出す
  test("見つからない文言は、文の切れ目で折り返せる", async () => {
    const { backend } = fakeBackend([]);
    render(<Panel backend={backend} platform={platform} />);
    const status = await screen.findByText(/見つかりません。/);
    expect(status.querySelector("wbr")?.previousSibling).toHaveTextContent(/見つかりません。$/);
  });
});

describe("Windows の弧", () => {
  const raised = async (monitors: MonitorInfo[]) => {
    const { backend } = fakeBackend(monitors);
    render(<Panel backend={backend} platform="windows" />);
    await act(async () => {});
    return screen.getAllByRole("listitem").map((item) => parseFloat(item.style.marginBottom));
  };

  it.each([four, six])("$name は、左右対称で、両端へ行くほど高い", async (model) => {
    const heights = await raised([model]);
    expect(heights).toHaveLength(model.inputs.length);
    expect(heights).toEqual([...heights].reverse());
    const left = heights.slice(0, heights.length / 2);
    expect(left).toEqual([...left].sort((a, b) => b - a));
    expect(new Set(left).size).toBe(left.length);
    expect(left.at(-1)).toBe(0);
  });

  it("入力が6つの機種があれば、4つのときより幅を広げる", async () => {
    const widthOf = async (monitors: MonitorInfo[]) => {
      const { backend } = fakeBackend(monitors);
      const { unmount } = render(<Panel backend={backend} platform="windows" />);
      await act(async () => {});
      const width = parseFloat(screen.getByRole("main").style.width);
      unmount();
      return width;
    };
    expect(await widthOf([])).toBe(320);
    expect(await widthOf([four])).toBe(320);
    expect(await widthOf([four, six])).toBeGreaterThan(400);
  });
});
