# ディスプレイ切り替えアプリ 実装計画

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** メニューバー（Windows はタスクトレイ）とショートカットから、LG 45GX950A-B の入力を切り替える常駐アプリを作る。

**Architecture:** Tauri 2 のアプリ。Rust 側が、命令を作る・モニターを探して送る・ショートカット・常駐を受け持つ。React 側は、パネルと設定の2つの窓を描くだけで、結果は Rust からのイベントで受け取る。モニターに送る部分だけを OS ごとに分け、ほかは共通にする。

**Tech Stack:** Tauri 2.13、Rust 1.100.1（edition 2024）、React 19、TypeScript 6、Vite 8、Tailwind 4、shadcn/ui、Vitest 5、Bun

**Spec:** `docs/superpowers/specs/2026-12-18-display-control-design.md`（見た目は `DESIGN.md` の「このアプリの決まり」と `docs/superpowers/specs/2026-12-18-display-control-mockups.html` の B と C）

## 進め方

2つの部に分け、部ごとにプルリクエストを1つ作る。部の途中では作らない。

- **第1部（Task 1〜8）：** この Mac（Intel、USB-C）で使えるものを作る。設計書と今のコミットも同じプルリクエストに入れる（ブランチは `initial-design`）
- **第2部（Task 9〜11）：** Windows に対応する。第1部が main に入った後、新しいブランチで行う。**始める条件：[shared-workflows#10](https://github.com/yamarag/shared-workflows/issues/10) が済み、新しい版が出ていること**

第1部の間、CI の Rust は Linux だけで動く。Mac 用のコードは、この Mac で「全部のチェック」を走らせて確かめる。

M4 の Mac mini への対応は [#3](https://github.com/yamarag/display-control/issues/3) で、この計画には含めない。

## Global Constraints

- 画面の文言は日本語。コミットメッセージは英語
- 送る命令は `50 84 03 F4 00 <値> <検査用の値>`。検査用の値は `0x6E` と前の6バイトの排他的論理和。I2C の書き込み先は `0x6E`
- 入力の値：USB-C = `0xD1`、DisplayPort = `0xD0`、HDMI 1 = `0x90`、HDMI 2 = `0x91`。ほかの値や命令は、試験でもモニターに送らない
- EDID の製造元が `GSM`（`1E 6D`）で、名前が `LG ULTRAGEAR+` のモニターにだけ送る。型番の数字では見分けない（USB-C では `0x9E9F`、HDMI では `0x9E9E` という報告があり、端子で変わる）
- 自動で送り直さない。送れたことを「切り替えました」と書かない。今の入力は表示しない
- ネットワークを使わない。書体も同梱する。秘密情報を扱わない
- EDID の実物をテストの見本やログに入れない（製造番号が入っており、公開リポジトリのため）。見本は合成する
- 道具の版は `mise.toml` で固定し、Rust は `{ version = "1.100.1", components = "rustfmt,clippy" }`。Tauri と追加の部品は 2系の安定版を使う（3.0 の試験版は使わない）
- `package.json` の `lint`・`typecheck`・`test`・`build` の名前は変えない。テストは `bun run test --run`
- Rust の部品は `lib.rs` から `pub mod` で出す（まだ使っていない部品が、`-D warnings` の未使用の警告で落ちないように）
- 各タスクの終わりに、手元で次が全部通ること（以下「全部のチェック」）：`bun run lint`、`bun run typecheck`、`bun run test --run`、`bun run build`、`cargo fmt --manifest-path src-tauri/Cargo.toml --check`、`cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings`、`cargo test --manifest-path src-tauri/Cargo.toml`（どれも `mise exec --` を付ける）

## Review Focus

1. 使っている間にモニターを抜き差しした：アプリを開き直さなくても、次に押したときに見つけ直して送る（Task 3）
2. ボタンの連打やキーの押しっぱなし：命令は1回だけで、画面が何度も暗くならない。送れなかった直後の押し直しは止めない（Task 3）
3. 設定のファイルが壊れている、または知らない中身が入っている：アプリは起動し、最初の値で動く（Task 4）
4. ほかのアプリが同じショートカットを使っている：アプリは起動し、ほかの端子のショートカットは効き、設定の画面で重なりが分かる（Task 4・7）
5. 設定でキーを記録している最中に、今のショートカットを押した：切り替えは起きず、その組み合わせが記録される。記録の途中で窓を閉じても、ショートカットは元どおり効く（Task 5・7）

## ファイルの構成

| ファイル | 役目 |
| --- | --- |
| `src-tauri/src/ddc/mod.rs` | `Input`、`DdcError`、`MonitorLink`、OS に合う送り方を選ぶ `platform_link()` |
| `src-tauri/src/ddc/packet.rs` | 切り替えの命令のバイト列 |
| `src-tauri/src/ddc/edid.rs` | 対象のモニターかどうかの判定 |
| `src-tauri/src/ddc/mac_framebuffer.rs` | Intel の Mac の送り方 |
| `src-tauri/src/ddc/nvapi.rs` | Windows（NVIDIA）の送り方（第2部） |
| `src-tauri/src/switcher.rs` | 1回だけ送ること、同時に押されたときの順番 |
| `src-tauri/src/settings.rs` | 設定のファイルの読み書き |
| `src-tauri/src/shortcuts.rs` | ショートカットの検査と登録 |
| `src-tauri/src/panel.rs` | アイコン、パネルの開け閉めと位置 |
| `src-tauri/src/lib.rs` | 組み立て、コマンド、自動起動 |
| `src/lib/inputs.ts` | 端子の一覧と名前 |
| `src/lib/platform.ts` | OS の見分け |
| `src/lib/shortcut.ts` | キー操作と文字列の変換 |
| `src/lib/backend.ts` | Rust のコマンドとイベントの窓口。画面はここだけを通す |
| `src/components/ConnectorIcon.tsx` | 端子の形の記号 |
| `src/panel/`、`src/settings/` | 2つの窓 |
| `src/styles.css` | テーマの値（`data-platform` ごと） |

---

## 第1部：この Mac で使えるものを作る

### Task 1: Tauri と React の土台

**Files:**

- Create: `index.html`、`vite.config.ts`、`tsconfig.app.json`、`tsconfig.node.json`、`components.json`、`src/main.tsx`、`src/App.tsx`、`src/styles.css`、`src/lib/utils.ts`、`src/test/setup.ts`、`src-tauri/`（`Cargo.toml`、`Cargo.lock`、`build.rs`、`tauri.conf.json`、`capabilities/default.json`、`icons/`、`src/main.rs`、`src/lib.rs`）
- Modify: `package.json`、`tsconfig.json`、`eslint.config.js`、`vitest.config.ts`、`mise.toml`、`.github/workflows/ci.yml`、`README.md`、`CLAUDE.md`
- Test: `src/App.test.tsx`

**Interfaces:**

- Produces: `App({ view }: { view: "panel" | "settings" })`。`main.tsx` が `getCurrentWindow().label` を `view` に渡す。窓の名前は `panel` と `settings`

- [ ] **Step 1:** `mise.toml` に Rust を足し、`mise install` を行う。`cargo --version` が 1.100.1 になることを確かめる
- [ ] **Step 2:** 一時フォルダで `bun create tauri-app`（React・TypeScript・Bun）を作り、`src-tauri/` とアイコンを取り込む。画面側の設定は game-collection の `tsconfig*.json`・`vite.config.ts`・`vitest.config.ts`・`eslint.config.js`・`components.json` に形をそろえる（E2E・中継役・Supabase・react-router の部分は入れない）。`tests/**` と `.claude/hooks` は `tsconfig.node.json` に入れる。`tests/scripts/` は今までどおり Node.js の環境で走らせる
- [ ] **Step 3:** `package.json` に `dev`・`tauri` を足し、`build` を `tsc -b && vite build`、`typecheck` を `tsc -b --noEmit` にする。`cargo` の名前は `display-control`、ライブラリは `display_control_lib`
- [ ] **Step 4:** 落ちるテストを書く

```tsx
it("窓の名前に合う画面を出す", () => {
  const { rerender } = render(<App view="panel" />);
  expect(screen.getByRole("main", { name: "入力を切り替える" })).toBeInTheDocument();
  rerender(<App view="settings" />);
  expect(screen.getByRole("main", { name: "ショートカットの設定" })).toBeInTheDocument();
});
```

- [ ] **Step 5:** `bun run test --run src/App.test.tsx` が落ちるのを確かめ、`App` を作って通す
- [ ] **Step 6:** `tauri.conf.json` を決める。`productName` は `ディスプレイ切り替え`、`identifier` は `io.github.yamarag.display-control`、`frontendDist` は `../dist`。`app.macOSPrivateApi` を `true` にし、`Cargo.toml` の `tauri` に `macos-private-api` と `tray-icon` を付ける。CSP は `default-src 'self'; style-src 'self' 'unsafe-inline'; font-src 'self'; connect-src ipc: http://ipc.localhost`（開発用の `devCsp` は別に置いてよい）。窓は次の2つで、どちらも `visible: false`
  - `panel`：幅 320・高さ 280、`decorations: false`、`transparent: true`、`resizable: false`、`skipTaskbar: true`、`alwaysOnTop: true`、`windowEffects: { effects: ["popover"], radius: 12 }`
  - `settings`：幅 480・高さ 420、`resizable: false`、題名は `ショートカットの設定`
- [ ] **Step 7:** `ci.yml` の `rust` を、ほかのジョブと同じ `@v1.0.1` で有効にする。`README.md` の表・チェック、`CLAUDE.md` の冒頭とテストの表に、React・Tauri・Rust を足す
- [ ] **Step 8:** 全部のチェックを通し、`feat: scaffold the Tauri and React app` でコミットする。CI の設定を変えたので、すぐプッシュして CI が通るまで見る

### Task 2: 命令のバイト列とモニターの判定

**Files:**

- Create: `src-tauri/src/ddc/mod.rs`、`src-tauri/src/ddc/packet.rs`、`src-tauri/src/ddc/edid.rs`（テストは各ファイルの `mod tests`）

**Interfaces:**

- Produces:

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Input { UsbC, DisplayPort, Hdmi1, Hdmi2 }   // "usbC" "displayPort" "hdmi1" "hdmi2"
impl Input { pub const ALL: [Input; 4]; pub fn code(self) -> u8; }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DdcError { MonitorNotFound, SendFailed, Unsupported }

pub trait MonitorLink: Send + Sync { fn switch(&self, input: Input) -> Result<(), DdcError>; }

pub fn switch_packet(input: Input) -> [u8; 7];       // packet.rs
pub fn is_target_monitor(edid: &[u8]) -> bool;       // edid.rs
```

- [ ] **Step 1:** 落ちるテストを書く

```rust
#[test]
fn builds_the_packets_that_worked_on_the_real_monitor() {
    assert_eq!(switch_packet(Input::UsbC), [0x50, 0x84, 0x03, 0xF4, 0x00, 0xD1, 0x9C]);
    assert_eq!(switch_packet(Input::DisplayPort), [0x50, 0x84, 0x03, 0xF4, 0x00, 0xD0, 0x9D]);
    assert_eq!(switch_packet(Input::Hdmi1), [0x50, 0x84, 0x03, 0xF4, 0x00, 0x90, 0xDD]);
    assert_eq!(switch_packet(Input::Hdmi2), [0x50, 0x84, 0x03, 0xF4, 0x00, 0x91, 0xDC]);
}

// sample_edid(mfg, name)：見出し、製造元、名前の記述子（0xFC）、最後に合計を0にする値だけを入れた128バイト
#[test]
fn accepts_only_the_lg_ultragear() {
    let lg = sample_edid([0x1E, 0x6D], "LG ULTRAGEAR+");
    assert!(is_target_monitor(&lg));
    assert!(!is_target_monitor(&sample_edid([0x06, 0x10], "Color LCD")));
    assert!(!is_target_monitor(&sample_edid([0x1E, 0x6D], "LG HDR 4K")));
    assert!(!is_target_monitor(&sample_edid([0x06, 0x10], "LG ULTRAGEAR+")));
}

#[test]
fn rejects_broken_edid() {
    let mut bad_sum = sample_edid([0x1E, 0x6D], "LG ULTRAGEAR+");
    bad_sum[127] ^= 0xFF;
    assert!(!is_target_monitor(&bad_sum));
    assert!(!is_target_monitor(&[]));
    assert!(!is_target_monitor(&[0u8; 128]));
}
```

- [ ] **Step 2:** `cargo test --manifest-path src-tauri/Cargo.toml ddc` が落ちるのを確かめ、実装して通す。EDID は、先頭128バイトの見出し（`00 FF FF FF FF FF FF 00`）・合計・製造元（8・9バイト目）・名前（54バイト目から18バイトずつの4つの記述子のうち `0xFC`。`0x0A` と空白で終わる）を見る
- [ ] **Step 3:** 全部のチェックを通し、`feat: build the LG input switch packets` でコミットする

### Task 3: この Mac からモニターに送る

**Files:**

- Create: `src-tauri/src/switcher.rs`、`src-tauri/src/ddc/mac_framebuffer.rs`
- Modify: `src-tauri/src/ddc/mod.rs`

**Interfaces:**

- Consumes: Task 2 の型と関数
- Produces:

```rust
pub fn platform_link() -> Box<dyn MonitorLink>;      // ddc/mod.rs
#[derive(Debug, PartialEq, Eq)] pub enum Outcome { Sent, Ignored }
pub const REPEAT_WINDOW: Duration = Duration::from_millis(1500);
impl Switcher {
    pub fn new(link: Box<dyn MonitorLink>) -> Self;
    pub fn switch(&self, input: Input, now: Instant) -> Result<Outcome, DdcError>;
}
```

- [ ] **Step 1:** `Switcher` の落ちるテストを書く。`FakeLink` は、送られた `Input` の記録と、次に返す結果の列を持つ

```rust
#[test] fn repeated_press_sends_once() {
    // 同じ入力を 0ms・100ms・1499ms で押す → Sent, Ignored, Ignored。送ったのは1回
}
#[test] fn same_input_is_sent_again_after_the_window() {
    // 0ms と 1500ms → どちらも Sent
}
#[test] fn different_input_is_sent_immediately() {
    // UsbC の 100ms 後に DisplayPort → どちらも Sent
}
#[test] fn failed_press_does_not_block_the_retry() {
    // 1回目は Err(MonitorNotFound)、100ms 後に同じ入力 → Sent（抜き差しの後も見つけ直す）
}
```

時間の基準は、最後に**送れた**時刻。無視した押下では延ばさない。送っている間は `Mutex` を持ったままにし、同時に押されても1つずつ送る

- [ ] **Step 2:** テストが落ちるのを確かめ、`Switcher` を作って通す
- [ ] **Step 3:** `MacFramebufferLink` を作る。押されるたびに次を行い、つなぎを使い回さない
  1. `IOFramebufferI2CInterface` のサービスを順に開く（`IOI2CInterfaceOpen`）
  2. EDID を読む：`sendAddress` `0xA0` に `[0x00]`、`replyAddress` `0xA1` から128バイト、`minReplyDelay` 10,000,000、送受とも `kIOI2CSimpleTransactionType`（= 1）。`IOI2CSendRequest` の戻り値と `result` が両方0で、`is_target_monitor` が真のものだけを使う
  3. `switch_packet` を `sendAddress` `0x6E` に1回送る。`replyTransactionType` は0
  4. 見つからなければ `MonitorNotFound`、送る呼び出しが失敗したら `SendFailed`。どの道を通っても、閉じて解放する
- [ ] **Step 4:** IOKit の関数（`IOServiceMatching`、`IOServiceGetMatchingServices`、`IOIteratorNext`、`IOObjectRelease`、`IOI2CInterfaceOpen`、`IOI2CInterfaceClose`、`IOI2CSendRequest`）は、`#[link(name = "IOKit", kind = "framework")]` で自分で宣言する（`objc2-io-kit` に I2C の関数がないため）。`IOI2CRequest` は `#[repr(C, packed(4))]` で、形をテストで固定する

```rust
#[test]
fn request_layout_matches_the_macos_sdk() {
    assert_eq!(size_of::<IOI2CRequest>(), 124);
    assert_eq!(offset_of!(IOI2CRequest, send_address), 8);
    assert_eq!(offset_of!(IOI2CRequest, reply_address), 12);
    assert_eq!(offset_of!(IOI2CRequest, min_reply_delay), 20);
    assert_eq!(offset_of!(IOI2CRequest, result), 28);
    assert_eq!(offset_of!(IOI2CRequest, send_bytes), 40);
    assert_eq!(offset_of!(IOI2CRequest, reply_bytes), 56);
    assert_eq!(offset_of!(IOI2CRequest, completion), 60);
    assert_eq!(offset_of!(IOI2CRequest, send_buffer), 68);
    assert_eq!(offset_of!(IOI2CRequest, reply_buffer), 76);
}
```

- [ ] **Step 5:** `platform_link()` は、Intel の Mac で `MacFramebufferLink`、ほか（Linux、Apple シリコン、今の Windows）で `Unsupported` を返すものを選ぶ。Mac のコードは `target_os = "macos"` でビルドし、Intel かどうかは `cfg!(target_arch = "x86_64")` で選ぶ（Apple シリコンの CI でもビルドと検査がされるように）
- [ ] **Step 6:** 実機用に `#[ignore = "real monitor"] fn real_monitor_switches_to_usb_c()` を足す。全部のチェックを通し、`feat: switch the monitor from the Intel Mac` でコミットする
- [ ] **Step 7:** 持ち主に、モニターに Windows を映してもらってから、`cargo test --manifest-path src-tauri/Cargo.toml real_monitor -- --ignored` を1回走らせる。Mac に切り替わることを見てもらう

### Task 4: 設定の保存とショートカットの検査

**Files:**

- Create: `src-tauri/src/settings.rs`、`src-tauri/src/shortcuts.rs`
- Modify: `src-tauri/Cargo.toml`（`tauri-plugin-global-shortcut` 2系、開発用に `tempfile`）

**Interfaces:**

- Produces:

```rust
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings { pub shortcuts: BTreeMap<Input, String>, pub autostart_initialized: bool }
impl Settings { pub fn load(path: &Path) -> Settings; pub fn save(&self, path: &Path) -> io::Result<()>; }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ShortcutError { Invalid, NeedsModifier, Duplicate, InUse, SaveFailed }

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShortcutState { pub input: Input, pub accelerator: Option<String>, pub error: Option<ShortcutError> }

pub trait Registrar { fn register(&self, accelerator: &str) -> bool; fn unregister(&self, accelerator: &str); }
impl<R: Registrar> ShortcutBook<R> {
    pub fn start(registrar: R, shortcuts: BTreeMap<Input, String>) -> Self;
    pub fn states(&self) -> Vec<ShortcutState>;                      // Input::ALL の順に4つ
    pub fn set(&mut self, input: Input, accelerator: Option<String>) -> Result<(), ShortcutError>;
    pub fn pause(&mut self); pub fn resume(&mut self);
    pub fn input_for(&self, accelerator: &str) -> Option<Input>;
    pub fn shortcuts(&self) -> BTreeMap<Input, String>;
}
```

- 最初の値は Mac・Windows とも `Control+Alt+Digit1`〜`Digit4`（USB-C・DisplayPort・HDMI 1・HDMI 2 の順）

- [ ] **Step 1:** `Settings` の落ちるテストを書く：ファイルがない・中身が `{broken`・`{"shortcuts":{"vga":"A"}}` のときは最初の値になる。保存して読むと同じになる。消したショートカット（空の `shortcuts`）は、読み直しても消えたまま
- [ ] **Step 2:** 落ちるのを確かめ、作って通す。保存は、同じフォルダの一時ファイルに書いてから置き換える
- [ ] **Step 3:** `ShortcutBook` の落ちるテストを書く（`FakeRegistrar` は、登録中の集合と、断る組み合わせを持つ）

```rust
#[test] fn one_conflict_does_not_stop_the_others() {
    // Digit2 だけ断る → states() の DisplayPort だけ error: Some(InUse)、ほかの3つは登録済み
}
#[test] fn rejects_bad_combinations_and_keeps_the_old_one() {
    // "Digit1" → NeedsModifier、"Shift+KeyA" → NeedsModifier、"Control+Nope" → Invalid、
    // ほかの端子と同じ組み合わせ → Duplicate、ほかのアプリが使用中 → InUse。
    // どれも、前の組み合わせが登録されたまま残る
}
#[test] fn paused_shortcuts_are_unregistered_and_come_back() {
    // pause() で登録中は0個、pause() 中に set() したものも resume() で登録される。resume() を2回呼んでも同じ
}
#[test] fn clearing_removes_the_registration() { /* set(UsbC, None) */ }
```

- [ ] **Step 4:** 落ちるのを確かめ、作って通す。組み合わせには Control・Alt・Super のどれかを必ず求める（文字の入力を邪魔しないため）。文字列の解釈と比べ方は、部品の `Shortcut` に任せる（`Ctrl+Alt+1` と `Control+Alt+Digit1` は同じと見なす）。`pause()` 中の `set()` は、登録できるかを一度登録して確かめ、すぐ外す
- [ ] **Step 5:** 全部のチェックを通し、`feat: store and validate shortcuts` でコミットする

### Task 5: 常駐、パネルの開け閉め、組み立て

**Files:**

- Create: `src-tauri/src/panel.rs`、`src-tauri/icons/tray.png`
- Modify: `src-tauri/src/lib.rs`、`src-tauri/Cargo.toml`（`tauri-plugin-autostart`・`tauri-plugin-single-instance` 2系）、`src-tauri/capabilities/default.json`

**Interfaces:**

- Consumes: `Switcher`、`ShortcutBook`、`Settings`
- Produces（画面との約束）：
  - コマンド：`switch_input(input)`、`get_shortcuts() -> ShortcutState[]`、`set_shortcut(input, accelerator | null) -> ShortcutState[]`（失敗は `ShortcutError` の文字列）、`set_shortcuts_paused(paused)`、`open_settings()`、`hide_panel()`
  - イベント：`switch-result`（`{ input: Input, error: DdcError | null }`。無視した押下では出さない）、`shortcuts-changed`（`ShortcutState[]`）
  - `pub fn panel_position(icon: Rect, panel: Size, screen: Rect) -> Point`、`pub fn should_open(visible: bool, since_hidden: Option<Duration>) -> bool`（`Rect`・`Size`・`Point` は、この中で決める整数の型。単位は物理ピクセル）

- [ ] **Step 1:** 位置と開け閉めの落ちるテストを書く
  - 上のメニューバーのアイコンなら、アイコンの真下に中央をそろえる。下のタスクバーなら、アイコンの真上。右端では画面の中に収める。左上が原点でない2台目の画面でも収める
  - 閉じているときは開く。開いているときは閉じる。閉じてから200ミリ秒以内なら開かない（アイコンを押すと、先に「外を押した」で閉じるため）
- [ ] **Step 2:** 落ちるのを確かめ、作って通す
- [ ] **Step 3:** `lib.rs` を組み立てる
  - 1つ目の部品は single-instance。2つ目を起動したら、今のパネルを開く
  - Mac では `ActivationPolicy::Accessory`（Dock に出さない）。窓の×は閉じずに隠す
  - アイコンは左クリックでパネル、右クリックで「終了」だけのメニュー。Mac ではテンプレート画像にする
  - パネルは、フォーカスが外れたら隠す
  - 切り替えは、ボタンもショートカットも同じ関数を通し、別スレッドで送ってから `switch-result` を出す。ショートカットは押したときだけ（離したときは送らない）
  - ショートカットで送れなかったときは、パネルを開いて知らせる
  - 設定の窓を隠す・フォーカスが外れるときは、必ず `resume()` する。画面から再開の合図が来なくても、ショートカットが止まったままにならないように
  - 自動起動は、リリースのビルドで `autostart_initialized` が偽のときに1回だけオンにする（持ち主が OS の設定で切ったら、勝手に戻さない。開発中のビルドは登録しない）
  - 設定のファイルは `app_config_dir()/settings.json`
  - 権限（capabilities）は、窓 `panel`・`settings` に、イベントの受け取りと上のコマンドに要るものだけ
- [ ] **Step 4:** 全部のチェックを通す。`bun run tauri dev` で、アイコンからの開け閉め、外を押して閉じること、`⌃⌥1` で命令が1回送られることを確かめる（モニターが暗くなるので、持ち主に先に伝える）
- [ ] **Step 5:** `feat: run from the menu bar with global shortcuts` でコミットする

### Task 6: パネルの画面（Mac の見た目）

**Files:**

- Create: `src/lib/inputs.ts`、`src/lib/platform.ts`、`src/lib/shortcut.ts`、`src/lib/backend.ts`、`src/components/ConnectorIcon.tsx`、`src/panel/Panel.tsx`
- Modify: `src/App.tsx`、`src/main.tsx`、`src/styles.css`、`DESIGN.md`
- Test: `src/lib/shortcut.test.ts`、`src/lib/platform.test.ts`、`src/panel/Panel.test.tsx`

**Interfaces:**

- Produces:

```ts
export type InputId = "usbC" | "displayPort" | "hdmi1" | "hdmi2";
export const INPUTS: readonly { id: InputId; name: string; connector: "usbC" | "displayPort" | "hdmi" }[];
// 名前は "USB-C" "DisplayPort" "HDMI 1" "HDMI 2"
export type Platform = "mac" | "windows";
export function detectPlatform(userAgent: string): Platform; // "Windows" を含めば windows、ほかは mac
export function formatShortcut(accelerator: string, platform: Platform): string;
export interface Backend {
  switchInput(input: InputId): Promise<void>;
  getShortcuts(): Promise<ShortcutState[]>;
  setShortcut(input: InputId, accelerator: string | null): Promise<ShortcutState[]>;
  setShortcutsPaused(paused: boolean): Promise<void>;
  openSettings(): Promise<void>;
  hidePanel(): Promise<void>;
  onSwitchResult(cb: (r: { input: InputId; error: DdcError | null }) => void): () => void;
  onShortcutsChanged(cb: (s: ShortcutState[]) => void): () => void;
}
export function Panel({ backend, platform }: { backend: Backend; platform: Platform }): JSX.Element;
```

- [ ] **Step 1:** 落ちるテストを書く
  - `formatShortcut("Control+Alt+Digit1", "mac")` は `⌃⌥1`、`"windows"` は `Ctrl+Alt+1`。`Control+Alt+Shift+Super+KeyA` は `⌃⌥⇧⌘A` と `Ctrl+Alt+Shift+Win+A`
  - パネル：4つのボタンが `INPUTS` の順に並ぶ。押すと、その端子で `switchInput` が1回呼ばれる。ショートカットがない端子には何も添えない
  - `switch-result` の `error: null` で、その端子だけが `data-lit="true"` になり、900ミリ秒後に消える。押しただけでは光らない
  - 失敗の文言：`monitorNotFound` は「モニターが見つかりません。つないでいるか確かめてください」、`sendFailed` は「切り替えの命令を送れませんでした」、`unsupported` は「この PC からの切り替えには、まだ対応していません」。`role="status"` に出し、次に送れたら消える。失敗してもボタンは押せる
  - Esc で `hidePanel`、「ショートカットを設定…」で `openSettings`
- [ ] **Step 2:** 落ちるのを確かめ、作って通す
- [ ] **Step 3:** Mac の見た目を作る（`DESIGN.md` の「Mac：端子のかたち」と見比べた案の B）。文言の場所は先に取っておき、出ても配置がずれないようにする。色は `data-platform` ごとのテーマの値だけを使う。書体は `@fontsource/ibm-plex-sans-jp`（400・600）。動きを減らす設定では、光り方の動きを止める。ダークの色を決め、文字と背景の明るさの比が 4.5:1 以上あることを確かめて `DESIGN.md` に書き足す
- [ ] **Step 4:** `bun run tauri dev` で、ライトとダークの両方を画面の写しで確かめる
- [ ] **Step 5:** 全部のチェックを通し、`feat: add the input panel` でコミットする

### Task 7: 設定の画面

**Files:**

- Create: `src/settings/Settings.tsx`、`src/settings/ShortcutField.tsx`
- Modify: `src/lib/shortcut.ts`、`src/App.tsx`
- Test: `src/settings/Settings.test.tsx`、`src/lib/shortcut.test.ts`

**Interfaces:**

- Consumes: Task 6 の `Backend`、`INPUTS`、`formatShortcut`
- Produces: `readShortcut(e: KeyboardEvent): { accelerator: string } | { error: "needsModifier" } | null`（修飾キーだけのときは `null`）。`e.code` を使い、並びは Control・Alt・Shift・Super

- [ ] **Step 1:** 落ちるテストを書く
  - `readShortcut`：Control と Alt と `Digit1` で `Control+Alt+Digit1`。`KeyA` だけ、Shift と `KeyA` は `needsModifier`。Control だけは `null`
  - 欄を押すと `setShortcutsPaused(true)` の後に「キーを押してください」と出る。キーを押すと `setShortcut` が呼ばれ、`setShortcutsPaused(false)` に戻る
  - 記録中の Esc と、欄の外への移動では、何も変えずに再開する。画面が消えるときも再開する
  - 「消す」で `setShortcut(id, null)`
  - 失敗の文言：`needsModifier` は「Control・Option・Command のどれかと組み合わせてください」（Windows は「Ctrl・Alt・Win のどれかと組み合わせてください」）、`duplicate` は「ほかの端子で使っています」、`inUse` は「ほかのアプリが使っているため、登録できません」、`invalid` は「この組み合わせは使えません」、`saveFailed` は「設定を保存できませんでした」。その端子の欄の下に出し、前の組み合わせは残す
  - 起動のときから重なっている端子は、開いたときに `inUse` の文言が出ている
- [ ] **Step 2:** 落ちるのを確かめ、作って通す
- [ ] **Step 3:** `bun run tauri dev` で確かめる：記録中に `⌃⌥1` を押しても切り替わらずに記録されること、記録の途中で窓を閉じた後もショートカットが効くこと、変えた値が開き直しても残ること
- [ ] **Step 4:** 全部のチェックを通し、`feat: add shortcut settings` でコミットする

### Task 8: 実機での確認と、第1部のプルリクエスト

**Files:**

- Modify: `README.md`、`CLAUDE.md`、`AGENTS.md`、設計書の「実機での確認」

- [ ] **Step 1:** `bun run tauri build` で作り、この Mac の「アプリケーション」に入れる。入れてよいかを先に持ち主に聞く
- [ ] **Step 2:** 持ち主と確かめる：4つのボタン、Windows が映っているときの `⌃⌥1` での引き寄せ、連打しても暗くなるのが1回だけ、モニターを抜いたときの文言とつなぎ直した後の切り替え、ログインし直した後の自動起動、「終了」
- [ ] **Step 3:** `README.md` に使い方・入れ方を書き、「雛形から作った後にやること」の節を消す。`CLAUDE.md` に、Tauri と実機の試験の節を足す。`AGENTS.md` に、P1 の観点として「決めた4つの値以外をモニターに送る変更、対象でないモニターに送りうる変更」を足す。結果を設計書に書く
- [ ] **Step 4:** 全部のチェックを通してコミットする。`codex review --base main` を1回行い、指摘を1件ずつ判断する
- [ ] **Step 5:** 最終レビューを行い、直すものを直す。プッシュして CI を確かめ、`CLAUDE.md` の決まりに沿ってプルリクエストを作り、Codex の自動レビューに対応する。マージは持ち主の依頼を待つ

---

## 第2部：Windows に対応する

### Task 9: Windows の送り方と CI

**Files:**

- Create: `src-tauri/src/ddc/nvapi.rs`
- Modify: `src-tauri/src/ddc/mod.rs`、`src-tauri/Cargo.toml`（Windows だけの依存に `libloading`）、`.github/workflows/ci.yml`

**Interfaces:**

- Consumes: `MonitorLink`、`switch_packet`、`is_target_monitor`
- Produces: `NvapiLink`。Windows の `platform_link()` が返す

- [ ] **Step 1:** `ci.yml` の共通ワークフローを、shared-workflows の新しい版に全部そろえる。`rust` を Linux・Mac・Windows の3つで呼ぶ（入力値の名前はその版の README に合わせる）。プッシュして3つとも通るまで直す
- [ ] **Step 2:** 構造体の形の落ちるテストを書く（64ビット）：`NvI2cInfoV3` は 64 バイトで `version` は `64 | 3 << 16`、`NvEdidV3` は 272 バイトで `version` は `272 | 3 << 16`。CI の Windows で落ちるのを確かめる
- [ ] **Step 3:** `NvapiLink` を作る。確認用のスクリプトで動いた手順と同じにする
  1. `nvapi64.dll` を読み込み、`nvapi_QueryInterface` で関数を得る：`Initialize` `0x0150E828`、`EnumPhysicalGPUs` `0xE5AC921F`、`GPU_GetConnectedOutputs` `0x1730BFC9`、`GPU_GetEDID` `0x37D32E69`、`I2CWrite` `0xE812EB07`
  2. つながっている出力を1ビットずつ見て、EDID の先頭128バイトが `is_target_monitor` のものを選ぶ
  3. `I2CWrite` を1回呼ぶ：`isDdcPort` 1、`devAddress` `0x6E`、`regAddress` は命令の1バイト目（`0x50`）で `regAddrSize` 1、`data` は残りの6バイト、`speed` `0xFFFF`、`speedKhz` 0、`isPortIdSet` 0
  4. DLL がない、または関数が得られないときは `Unsupported`。モニターがなければ `MonitorNotFound`。書き込みの失敗は `SendFailed`
- [ ] **Step 4:** 全部のチェックと CI を通し、`feat: switch the monitor from Windows with NVAPI` でコミットする

### Task 10: Windows の見た目

**Files:**

- Modify: `src/panel/Panel.tsx`、`src/styles.css`、`src/main.tsx`
- Test: `src/panel/Panel.test.tsx`、`src/settings/Settings.test.tsx`

- [ ] **Step 1:** パネルと設定のテストを、`platform` が `mac` と `windows` の両方で走るようにする（`describe.each`）。Windows では、設定への入り口が「設定」、ショートカットが `Ctrl+Alt+1` の形になることを足す。落ちるのを確かめる
- [ ] **Step 2:** `DESIGN.md` の「Windows：有機 EL の黒」と見比べた案の C のとおりに作る。OS がライトでも黒のまま。書体は `@fontsource/murecho`（300・500・700）で、使う OS の書体だけを読み込む
- [ ] **Step 3:** 開発中だけ `?platform=windows` で見た目を替えられるようにし（`import.meta.env.DEV` のときだけ）、この Mac で画面の写しを撮って確かめる。文字と背景の明るさの比が 4.5:1 以上あることも確かめる
- [ ] **Step 4:** 全部のチェックを通し、`feat: add the Windows look` でコミットする

### Task 11: Windows の実機での確認と、第2部のプルリクエスト

- [ ] **Step 1:** Windows で作って入れる手順を `README.md` に書く（mise、Visual Studio の C++ のビルドツール、`bun run tauri build`）
- [ ] **Step 2:** 持ち主にお願いする確認を、このリポジトリのイシューにする：入れ方、4つのボタン、Mac が映っているときの `Ctrl+Alt+2` での引き寄せ、連打、パネルの位置、見た目、自動起動、「終了」
- [ ] **Step 3:** 結果を受けて直し、設計書に書く。`codex review --base main` を1回行い、最終レビューの後、Task 8 の Step 5 と同じ手順でプルリクエストを作る
