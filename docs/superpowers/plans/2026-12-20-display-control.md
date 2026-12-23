# ディスプレイ切り替えアプリ 実装計画

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** メニューバー（Windows はタスクトレイ）とショートカットから、つながっているモニターの入力を切り替える常駐アプリを作る。最初の機種は LG の 45GX950A-B・45GX950B-B・43UD79T-B と、EIZO の EV2785。

**Architecture:** Tauri 2 のアプリ。Rust 側が、命令を作る・モニターを探して送る・ショートカット・常駐を受け持つ。React 側は、パネルと設定の2つの窓を描くだけで、結果は Rust からのイベントで受け取る。機種の違いは Rust の中の表にまとめ、画面は表から来た入力を並べるだけにする。モニターに送る部分だけを OS ごとに分ける。

**Tech Stack:** Tauri 2.13、Rust 1.100.1（edition 2024）、React 19、TypeScript 6、Vite 8、Tailwind 4、shadcn/ui、Vitest 5、Bun

**Spec:** `docs/superpowers/specs/2026-12-18-display-control-design.md`（見た目は `DESIGN.md` の「このアプリの決まり」と `docs/superpowers/specs/2026-12-18-display-control-mockups.html` の B と C）

## 進め方

2つの部に分け、部ごとにプルリクエストを1つ作る。部の途中では作らない。

- **第1部（Task 1〜9）：** この Mac（Intel、USB-C）で使えるものを作る。設計書と今のコミットも同じプルリクエストに入れる（ブランチは `initial-design`）
- **第2部（Task 10〜12）：** Windows に対応する。第1部が main に入った後、新しいブランチで行う。**始める条件：[shared-workflows#10](https://github.com/yamarag/shared-workflows/issues/10) が済み、新しい版が出ていること**

第1部の間、CI の Rust は Linux だけで動く。Mac 用のコードは、この Mac で「全部のチェック」を走らせて確かめる。

**45GX950B-B（[#4](https://github.com/yamarag/display-control/issues/4)）と EV2785（[#5](https://github.com/yamarag/display-control/issues/5)）と 43UD79T-B（[#6](https://github.com/yamarag/display-control/issues/6)）の確認：** 実装と並行して、つなげるようになったときに使い捨ての試作で確かめる。機種の表に入れるのはその後で、遅くとも Task 9 の前に済ませる。待つ間もほかのタスクは進められる。

M4 の Mac mini への対応は [#3](https://github.com/yamarag/display-control/issues/3) で、この計画には含めない。

## Global Constraints

- 画面の文言は日本語。コミットメッセージは英語
- LG に送る命令は `<送り元> 84 03 <番号> 00 <値> <検査用の値>`。検査用の値は `0x6E` と前の6バイトの排他的論理和。I2C の書き込み先は `0x6E`
- 45GX950A-B：送り元 `0x50`、番号 `0xF4`、USB-C = `0xD1`、DisplayPort = `0xD0`、HDMI 1 = `0x90`、HDMI 2 = `0x91`
- EV2785：USB の `056D:4036` に、番号2のフィーチャーレポート `02 01 FF 48 00 00 00 <値の下の桁> <値の上の桁>` を0で埋めて40バイトで送る。USB-C = `0x0301`、DisplayPort = `0x0300`、HDMI 1 = `0x0400`、HDMI 2 = `0x0401`（どれも見込み。#5 で確かめてから表に入れる）。切り替えられるのは USB でつないだ PC だけ
- 43UD79T-B：入力は6つ。命令と番号は #6 で確かめるまで分からない
- いつも、そのときつながっているモニターで判断する。パネル・設定には、つながっている機種だけを出す
- 実機で確かめていない機種・番号・値を、表に入れない。試験でも送らない。例外は 45GX950A-B の HDMI 2（`0x91`）だけ（同じ機種での報告の値で、ほかの3つは報告どおりだったため）
- モニターは、EDID の製造元（`GSM` は `1E 6D`）と型番の数字で見分ける（EV2785 は USB の番号）。名前では見分けない。表にない数字のモニターには送らない。45GX950A-B の数字は `0x9E9F`（USB-C で確認）と `0x9E9D`（DisplayPort で確認）。HDMI の数字は、#3 で確かめたものだけを足す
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
3. 設定のファイルが壊れている、または知らない中身が入っている：アプリは起動し、最初の値で動く（Task 5）
4. ほかのアプリが同じショートカットを使っている：アプリは起動し、ほかの端子のショートカットは効く。登録できなければ、設定の画面で分かる（Task 5・8）。Mac では重なっても登録できてしまうので分からない（設計書の「設定」）
5. 設定でキーを記録している最中に、今のショートカットを押した：切り替えは起きず、その組み合わせが記録される。記録の途中で窓を閉じても、ショートカットは元どおり効く（Task 6・8）

## ファイルの構成

| ファイル | 役目 |
| --- | --- |
| `src-tauri/src/monitor/models.rs` | 機種の表と、「機種/入力」の指定 |
| `src-tauri/src/monitor/mod.rs` | `SwitchError`、`MonitorLink`、OS に合う送り方を選ぶ `platform_link()` |
| `src-tauri/src/monitor/packet.rs` | 切り替えの命令のバイト列 |
| `src-tauri/src/monitor/edid.rs` | EDID から機種を見分ける |
| `src-tauri/src/monitor/mac_framebuffer.rs` | Intel の Mac の送り方 |
| `src-tauri/src/monitor/eizo_usb.rs` | EIZO の USB の送り方（Mac と Windows で共通） |
| `src-tauri/src/monitor/nvapi.rs` | Windows（NVIDIA）の送り方（第2部） |
| `src-tauri/src/switcher.rs` | 1回だけ送ること、同時に押されたときの順番 |
| `src-tauri/src/settings.rs` | 設定のファイルの読み書き |
| `src-tauri/src/shortcuts.rs` | ショートカットの検査と登録 |
| `src-tauri/src/worker.rs` | ショートカットと設定を扱い、命令を順に送るスレッド（主スレッドを待たせないため、Task 6 で足した） |
| `src-tauri/src/panel.rs` | アイコン、パネルの開け閉めと位置 |
| `src-tauri/src/lib.rs` | 組み立て、コマンド、自動起動 |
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

### Task 2: 機種の表、命令のバイト列、モニターの判定

**Files:**

- Create: `src-tauri/src/monitor/mod.rs`、`src-tauri/src/monitor/models.rs`、`src-tauri/src/monitor/packet.rs`、`src-tauri/src/monitor/edid.rs`（テストは各ファイルの `mod tests`）

**Interfaces:**

- Produces:

```rust
// models.rs
pub enum Method {
    Ddc { manufacturer: [u8; 2], product_codes: &'static [u16], source: u8, code: u8 },
    EizoUsb { product_id: u16 },
}
pub enum Connector { UsbC, DisplayPort, Hdmi }       // "usbC" "displayPort" "hdmi"
pub struct ModelInput { pub id: &'static str, pub name: &'static str, pub connector: Connector,
                        pub value: u16 }
pub struct Model { pub id: &'static str, pub name: &'static str, pub method: Method, pub inputs: &'static [ModelInput] }
impl Model { pub fn default_shortcut(index: usize) -> Option<String>; }   // 0 → "Control+Alt+Digit1" … 8 → Digit9、9以上は None
pub static MODELS: &[Model];
#[derive(Clone, Copy)] pub struct Target { pub model: &'static Model, pub input: &'static ModelInput }
impl Target { pub fn parse(models: &'static [Model], key: &str) -> Option<Target>; pub fn key(&self) -> String; }
// key は "45gx950a/usbC" の形。比べるのは key で行う

// mod.rs
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SwitchError { MonitorNotFound, SameModelTwice, SharedShortcut, SendFailed, Unsupported }
pub trait MonitorLink: Send + Sync {
    fn connected(&self) -> Result<Vec<&'static Model>, SwitchError>;   // 同じ機種が2台なら2つ入る
    fn switch(&self, target: Target) -> Result<(), SwitchError>;
}

pub fn switch_packet(source: u8, code: u8, value: u8) -> [u8; 7];                            // packet.rs
pub fn identify(models: &'static [Model], edid: &[u8]) -> Option<&'static Model>;           // edid.rs
```

- 45GX950A-B は `id` が `45gx950a`、入力の `id` は `usbC`・`displayPort`・`hdmi1`・`hdmi2`
- 45GX950B-B は #4 が済んだら、`id` を `45gx950b` にして足す
- EV2785 は #5 が済んだら、`id` を `ev2785` にして足す
- 43UD79T-B は #6 が済んだら、`id` を `43ud79t`、入力の `id` を `usbC`・`displayPort`・`hdmi1`〜`hdmi4` にして足す

- [ ] **Step 1:** 落ちるテストを書く。機種の見分けのテストには、`MODELS` ではなく、テスト用の2機種の表（型番の数字 `0x9E9F`・`0x9E9E` と、`0x1234`）を使う

```rust
#[test]
fn builds_the_packets_that_worked_on_the_real_monitor() {
    let packet = |key| { let t = Target::parse(MODELS, key).unwrap(); 
        let Method::Ddc { source, code, .. } = t.model.method else { panic!() };
        switch_packet(source, code, u8::try_from(t.input.value).unwrap()) };
    assert_eq!(packet("45gx950a/usbC"), [0x50, 0x84, 0x03, 0xF4, 0x00, 0xD1, 0x9C]);
    assert_eq!(packet("45gx950a/displayPort"), [0x50, 0x84, 0x03, 0xF4, 0x00, 0xD0, 0x9D]);
    assert_eq!(packet("45gx950a/hdmi1"), [0x50, 0x84, 0x03, 0xF4, 0x00, 0x90, 0xDD]);
    assert_eq!(packet("45gx950a/hdmi2"), [0x50, 0x84, 0x03, 0xF4, 0x00, 0x91, 0xDC]);
}

#[test]
fn table_has_no_clashes() {
    // MODELS の中で、機種の id、（製造元, 型番の数字）の組、USB の番号、key が重ならない。Ddc の機種の値はどれも 0xFF 以下
}

#[test]
fn unknown_targets_are_rejected() {
    // "45gx950a/vga"、"nope/usbC"、"" は None
}

// sample_edid(mfg, product)：見出し、製造元、型番の数字（10・11バイト目。下の桁が先）、最後に合計を0にする値だけを入れた128バイト
#[test]
fn identifies_models_by_product_code() {
    // [0x1E, 0x6D] と 0x9E9F、0x9E9E → 1つ目の機種。0x1234 → 2つ目の機種
    // [0x1E, 0x6D] と 0x0001 → None。[0x06, 0x10] と 0x9E9F → None
}

#[test]
fn rejects_broken_edid() {
    // 合計が合わないもの、空、すべて0の128バイト、127バイト → None
}
```

- [ ] **Step 2:** `cargo test --manifest-path src-tauri/Cargo.toml monitor` が落ちるのを確かめ、実装して通す。EDID は、先頭128バイトの見出し（`00 FF FF FF FF FF FF 00`）・合計・製造元（8・9バイト目）・型番の数字を見る
- [ ] **Step 3:** 全部のチェックを通し、`feat: add the monitor model table and switch packets` でコミットする

### Task 3: この Mac からモニターに送る

**Files:**

- Create: `src-tauri/src/switcher.rs`、`src-tauri/src/monitor/mac_framebuffer.rs`
- Modify: `src-tauri/src/monitor/mod.rs`

**Interfaces:**

- Consumes: Task 2 の型と関数
- Produces:

```rust
pub fn platform_link() -> Box<dyn MonitorLink>;      // monitor/mod.rs
#[derive(Debug, PartialEq, Eq)] pub enum Outcome { Sent, Ignored }
pub const REPEAT_WINDOW: Duration = Duration::from_millis(1500);
impl Switcher {
    pub fn new(link: Box<dyn MonitorLink>) -> Self;
    pub fn connected(&self) -> Result<Vec<&'static Model>, SwitchError>;
    pub fn switch(&self, target: Target, now: Instant) -> Result<Outcome, SwitchError>;
}
```

- [ ] **Step 1:** `Switcher` の落ちるテストを書く。`FakeLink` は、送られた `Target` の key の記録と、次に返す結果の列を持つ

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
#[test] fn same_connector_on_another_model_is_sent_immediately() {
    // 1つ目の機種の usbC の 100ms 後に、2つ目の機種の usbC → どちらも Sent
}
#[test] fn failed_press_does_not_block_the_retry() {
    // 1回目は Err(MonitorNotFound)、100ms 後に同じ入力 → Sent（抜き差しの後も見つけ直す）
}
```

時間の基準は、最後に**送れた**時刻。無視した押下では延ばさない。送っている間は `Mutex` を持ったままにし、同時に押されても1つずつ送る

- [ ] **Step 2:** テストが落ちるのを確かめ、`Switcher` を作って通す
- [ ] **Step 3:** `MacFramebufferLink` を作る。押されるたびに次を行い、つなぎを使い回さない。**1 と 2 は 2026-12-20 にやめた。** 抜いた直後に全部の口へ問い合わせ、Mac が固まったと見られるため。今は IORegistry にある EDID の写しで探し、I2C の口は 3 で送るときに1つだけ開く（設計書の「作り」）
  1. `IOFramebufferI2CInterface` のサービスを順に開く（`IOI2CInterfaceOpen`）
  2. EDID を読む：`sendAddress` `0xA0` に `[0x00]`、`replyAddress` `0xA1` から128バイト、`minReplyDelay` 10,000,000、送受とも `kIOI2CSimpleTransactionType`（= 1）。`IOI2CSendRequest` の戻り値と `result` が両方0で、`identify` で機種が分かったものだけを使う
  3. 押された機種がちょうど1台のときだけ、`switch_packet` を `sendAddress` `0x6E` に1回送る。`replyTransactionType` は0。`connected()` は 2 までを行う
  4. 見つからなければ `MonitorNotFound`、2台以上なら `SameModelTwice`、送る呼び出しが失敗したら `SendFailed`。どの道を通っても、閉じて解放する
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

### Task 4: EIZO のモニターに USB で送る

**Files:**

- Create: `src-tauri/src/monitor/eizo_usb.rs`
- Modify: `src-tauri/src/monitor/mod.rs`、`src-tauri/Cargo.toml`（Mac と Windows だけの依存に `hidapi` 2系）

**Interfaces:**

- Consumes: Task 2 の型、Task 3 の `platform_link()`
- Produces:

```rust
pub fn set_input_report(value: u16) -> [u8; 40];                    // eizo_usb.rs
pub fn accepted(ack: &[u8], sent: &[u8; 40]) -> bool;               // eizo_usb.rs
pub struct EizoUsbLink;                                             // MonitorLink
pub struct CombinedLink { pub ddc: Box<dyn MonitorLink>, pub usb: Box<dyn MonitorLink> }   // mod.rs。MonitorLink
```

- [ ] **Step 1:** 落ちるテストを書く

```rust
#[test] fn builds_the_input_report() {
    let report = set_input_report(0x0301);
    assert_eq!(report[..9], [0x02, 0x01, 0xFF, 0x48, 0x00, 0x00, 0x00, 0x01, 0x03]);
    assert!(report[9..].iter().all(|b| *b == 0));
}
#[test] fn checks_the_acknowledgement() {
    // 07 の後に、送ったものの 1〜6 バイト目が続けば true。先頭が違う、途中が違う、7バイト未満は false
}
#[test] fn combined_link_uses_the_link_for_the_model() {
    // テスト用の Ddc の機種は ddc にだけ、EizoUsb の機種は usb にだけ送る
}
#[test] fn one_failing_link_does_not_hide_the_other() {
    // connected()：ddc が Err(Unsupported)、usb が1台 → その1台。両方 Ok で空 → 空。
    // 見つかったものがなく、どちらかが Err → その Err
}
```

- [ ] **Step 2:** 落ちるのを確かめ、作って通す
- [ ] **Step 3:** `EizoUsbLink` を作る。押されるたびに機器を探し直し、つなぎを使い回さない
  1. 製造元 `0x056D` で、製品の番号が表にある機器を探す。同じ機器が何度も並ぶことがあるので、`path` でまとめて台数を数える
  2. 押された機種がちょうど1台のときだけ開き、`set_input_report` を `send_feature_report` で1回送る。50ミリ秒待って番号7（8バイト）を読む
  3. 見つからなければ `MonitorNotFound`、2台以上なら `SameModelTwice`。開けない・送れない・`accepted` が偽なら `SendFailed`。番号7が読めないだけなら、送れたとみなす（切り替えで USB が切れる機種があるため）
- [ ] **Step 4:** `platform_link()` を、OS ごとの送り方と `EizoUsbLink` を合わせた `CombinedLink` にする。Linux の `usb` は `Unsupported` を返すだけにする
- [ ] **Step 5:** 全部のチェックを通し、`feat: switch EIZO monitors over USB` でコミットする。実機の試験は #5 の後に、Task 3 と同じ形（`#[ignore]`）で行う

### Task 5: 設定の保存とショートカットの検査

**Files:**

- Create: `src-tauri/src/settings.rs`、`src-tauri/src/shortcuts.rs`
- Modify: `src-tauri/Cargo.toml`（`tauri-plugin-global-shortcut` 2系、開発用に `tempfile`）

**Interfaces:**

- Produces:

```rust
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings { pub shortcuts: BTreeMap<String, Option<String>>, pub autostart_initialized: bool }
// shortcuts のキーは Target の key。値の null は「持ち主が消した」、キーがないのは「まだ決めていない」（最初の値を使う）
impl Settings { pub fn load(path: &Path) -> Settings; pub fn save(&self, path: &Path) -> io::Result<()>; }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ShortcutError { Invalid, NeedsModifier, Duplicate, InUse, SaveFailed }

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShortcutState { pub target: String, pub accelerator: Option<String>, pub error: Option<ShortcutError> }

pub trait Registrar { fn register(&self, accelerator: &str) -> bool; fn unregister(&self, accelerator: &str); }
impl<R: Registrar> ShortcutBook<R> {
    pub fn start(registrar: R, models: &'static [Model], saved: &BTreeMap<String, Option<String>>) -> Self;
    pub fn states(&self) -> Vec<ShortcutState>;                      // 表の順に、すべての機種のすべての入力
    pub fn set(&mut self, target: Target, accelerator: Option<String>) -> Result<(), ShortcutError>;
    pub fn pause(&mut self); pub fn resume(&mut self);
    pub fn targets_for(&self, accelerator: &str) -> Vec<Target>;     // 同じキーを使う、違う機種の入力
    pub fn to_saved(&self) -> BTreeMap<String, Option<String>>;
}
```

- 最初の値は `Model::default_shortcut`（どの機種も、表の順に Digit1 から）。Mac・Windows で同じ
- 違う機種は同じ組み合わせを使える。OS への登録は組み合わせごとに1回だけで、使う入力が1つもなくなったら外す

- [ ] **Step 1:** `Settings` の落ちるテストを書く：ファイルがない・中身が `{broken` のときは空の設定になる。保存して読むと同じになる（`null` も残る）
- [ ] **Step 2:** 落ちるのを確かめ、作って通す。保存は、同じフォルダの一時ファイルに書いてから置き換える
- [ ] **Step 3:** `ShortcutBook` の落ちるテストを書く（`FakeRegistrar` は、登録中の集合と、断る組み合わせを持つ）

```rust
#[test] fn saved_values_are_merged_with_the_table() {
    // キーがない入力は最初の値。null の入力は登録しない。表にないキー "vga/x" は無視し、ほかは効く
    // 同じ機種の中で、保存済みの値と最初の値が重なったら、保存済みを優先し、最初の値の方は空にする
}
#[test] fn one_conflict_does_not_stop_the_others() {
    // Digit2 だけ断る → states() の DisplayPort だけ error: Some(InUse)、ほかの3つは登録済み
}
#[test] fn models_can_share_a_shortcut() {
    // 2つの機種の1番目はどちらも Digit1 → 登録は1回。targets_for は2つ返す。
    // 片方を消しても登録は残り、両方消すと外れる
}
#[test] fn rejects_bad_combinations_and_keeps_the_old_one() {
    // "Digit1" → NeedsModifier、"Shift+KeyA" → NeedsModifier、"Control+Nope" → Invalid、
    // 同じ機種のほかの入力と同じ組み合わせ → Duplicate、ほかのアプリが使用中 → InUse。
    // どれも、前の組み合わせが登録されたまま残る
}
#[test] fn paused_shortcuts_are_unregistered_and_come_back() {
    // pause() で登録中は0個、pause() 中に set() したものも resume() で登録される。resume() を2回呼んでも同じ
}
#[test] fn clearing_removes_the_registration() { /* set(usbC, None)。to_saved() では null になる */ }
```

- [ ] **Step 4:** 落ちるのを確かめ、作って通す。組み合わせには Control・Alt・Super のどれかを必ず求める（文字の入力を邪魔しないため）。文字列の解釈と比べ方は、部品の `Shortcut` に任せる（`Ctrl+Alt+1` と `Control+Alt+Digit1` は同じと見なす）。`pause()` 中の `set()` は、登録できるかを一度登録して確かめ、すぐ外す
- [ ] **Step 5:** 全部のチェックを通し、`feat: store and validate shortcuts` でコミットする

### Task 6: 常駐、パネルの開け閉め、組み立て

**Files:**

- Create: `src-tauri/src/panel.rs`、`src-tauri/icons/tray.png`
- Modify: `src-tauri/src/lib.rs`、`src-tauri/Cargo.toml`（`tauri-plugin-autostart`・`tauri-plugin-single-instance` 2系）、`src-tauri/capabilities/default.json`

**Interfaces:**

- Consumes: `Switcher`、`ShortcutBook`、`Settings`
- Produces（画面との約束）：
  - コマンド：`connected_monitors() -> MonitorInfo[]`（失敗は `SwitchError` の文字列）、`switch_input(target)`、`get_shortcuts() -> ShortcutState[]`、`set_shortcut(target, accelerator | null) -> ShortcutState[]`（失敗は `ShortcutError` の文字列）、`set_shortcuts_paused(paused)`、`open_settings()`、`hide_panel()`
  - `MonitorInfo` は `{ id, name, inputs: { target, name, connector }[] }`。同じ機種が2台でも1つにまとめる。表にない `target` は受け付けない
  - イベント：`window-opened`（パネルか設定の窓を開くたび、その窓に。画面はここでつながっているモニターを調べ直す）、`switch-result`（`{ target: string | null, error: SwitchError | null }`。1つに決まらなかったときの `target` は `null`。無視した押下では出さない）、`shortcuts-changed`（`ShortcutState[]`）
  - `pub fn panel_position(icon: Rect, panel: Size, screen: Rect) -> Point`、`pub fn should_open(visible: bool, since_hidden: Option<Duration>) -> bool`（`Rect`・`Size`・`Point` は、この中で決める整数の型。単位は物理ピクセル）

- [ ] **Step 1:** 位置と開け閉めの落ちるテストを書く
  - 上のメニューバーのアイコンなら、アイコンの真下に中央をそろえる。下のタスクバーなら、アイコンの真上。右端では画面の中に収める。左上が原点でない2台目の画面でも収める
  - 閉じているときは開く。開いているときは閉じる。閉じてから200ミリ秒以内なら開かない（アイコンを押すと、先に「外を押した」で閉じるため）
  - `pub fn pick_target(candidates: &[Target], connected: &[&Model]) -> Result<Target, SwitchError>`：つながっている機種の候補が1つならそれ、なければ `MonitorNotFound`、違う機種で2つ以上なら `SharedShortcut`。同じ機種が `connected` に2つあっても候補は1つと数える（後の `switch` が `SameModelTwice` を返す）
- [ ] **Step 2:** 落ちるのを確かめ、作って通す
- [ ] **Step 3:** `lib.rs` を組み立てる
  - 1つ目の部品は single-instance。2つ目を起動したら、今のパネルを開く
  - Mac では `ActivationPolicy::Accessory`（Dock に出さない）。窓の×は閉じずに隠す
  - アイコンは左クリックでパネル、右クリックで「終了」だけのメニュー。Mac ではテンプレート画像にする
  - パネルは、フォーカスが外れたら隠す
  - 切り替えは、ボタンもショートカットも同じ関数を通し、別スレッドで送ってから `switch-result` を出す。ショートカットは押したときだけ（離したときは送らない）で、`targets_for` と `connected()` から `pick_target` で1つに決める
  - ショートカットで送れなかったときは、パネルを開いて知らせる
  - 設定の窓を隠す・フォーカスが外れるときは、必ず `resume()` する。画面から再開の合図が来なくても、ショートカットが止まったままにならないように
  - 自動起動は、リリースのビルドで `autostart_initialized` が偽のときに1回だけオンにする（持ち主が OS の設定で切ったら、勝手に戻さない。開発中のビルドは登録しない）
  - 設定のファイルは `app_config_dir()/settings.json`
  - 権限（capabilities）は、窓 `panel`・`settings` に、イベントの受け取りと上のコマンドに要るものだけ
- [ ] **Step 4:** 全部のチェックを通す。`bun run tauri dev` で、アイコンからの開け閉め、外を押して閉じること、`⌃⌥1` で命令が1回送られることを確かめる（モニターが暗くなるので、持ち主に先に伝える）
- [ ] **Step 5:** `feat: run from the menu bar with global shortcuts` でコミットする

### Task 7: パネルの画面（Mac の見た目）

**Files:**

- Create: `src/lib/platform.ts`、`src/lib/shortcut.ts`、`src/lib/backend.ts`、`src/components/ConnectorIcon.tsx`、`src/panel/Panel.tsx`
- Modify: `src/App.tsx`、`src/main.tsx`、`src/styles.css`、`DESIGN.md`
- Test: `src/lib/shortcut.test.ts`、`src/lib/platform.test.ts`、`src/panel/Panel.test.tsx`

**Interfaces:**

- Produces:

```ts
export type SwitchError = "monitorNotFound" | "sameModelTwice" | "sharedShortcut" | "sendFailed" | "unsupported";
export interface MonitorInput { target: string; name: string; connector: "usbC" | "displayPort" | "hdmi" }
export interface MonitorInfo { id: string; name: string; inputs: MonitorInput[] }
export interface ShortcutState { target: string; accelerator: string | null; error: ShortcutError | null }
export type Platform = "mac" | "windows";
export function detectPlatform(userAgent: string): Platform; // "Windows" を含めば windows、ほかは mac
export function formatShortcut(accelerator: string, platform: Platform): string;
export interface Backend {
  connectedMonitors(): Promise<MonitorInfo[]>;
  switchInput(target: string): Promise<void>;
  getShortcuts(): Promise<ShortcutState[]>;
  setShortcut(target: string, accelerator: string | null): Promise<ShortcutState[]>;
  setShortcutsPaused(paused: boolean): Promise<void>;
  openSettings(): Promise<void>;
  hidePanel(): Promise<void>;
  onWindowOpened(cb: () => void): () => void;
  onSwitchResult(cb: (r: { target: string | null; error: SwitchError | null }) => void): () => void;
  onShortcutsChanged(cb: (s: ShortcutState[]) => void): () => void;
}
export function Panel({ backend, platform }: { backend: Backend; platform: Platform }): JSX.Element;
```

- [ ] **Step 1:** 落ちるテストを書く
  - `formatShortcut("Control+Alt+Digit1", "mac")` は `⌃⌥1`、`"windows"` は `Ctrl+Alt+1`。`Control+Alt+Shift+Super+KeyA` は `⌃⌥⇧⌘A` と `Ctrl+Alt+Shift+Win+A`
  - 1台のとき：ボタンが表の順に並び（入力が4つの機種と6つの機種の両方で）、機種の名前は出ない。2台以上のとき：機種の名前が見出しになり、それぞれの下にその機種のボタンが並ぶ（同じ名前のボタンも、見出しと合わせて読み上げで区別できる）
  - `window-opened` のたびに調べ直す。調べている間は、前の並びを出したままにする。途中で別の結果が届いても、最後に始めた分だけを使う
  - 1台もないとき：「対応しているモニターが見つかりません。つないでいるか確かめてください」と「もう一度探す」、小さく「EV2785 は、モニターの USB-C の口につないだ PC からだけ切り替えられます」が出る
  - ボタンを押すと、その `target` で `switchInput` が1回呼ばれる。ショートカットがない端子には何も添えない
  - `switch-result` の `error: null` で、その端子だけが `data-lit="true"` になり、900ミリ秒後に消える。押しただけでは光らない
  - 失敗の文言：`monitorNotFound` は「対応しているモニターが見つかりません。つないでいるか確かめてください」、`sharedShortcut` は「つながっている複数のモニターで、同じショートカットを使っています。設定で変えてください」、`sameModelTwice` は「同じ機種が2台つながっているため、切り替えられません」、`sendFailed` は「切り替えの命令を送れませんでした」、`unsupported` は「この PC からの切り替えには、まだ対応していません」。`role="status"` に出し、次に送れたら消える。失敗してもボタンは押せる
  - Esc で `hidePanel`、「ショートカットを設定…」で `openSettings`
- [ ] **Step 2:** 落ちるのを確かめ、作って通す
- [ ] **Step 3:** Mac の見た目を作る（`DESIGN.md` の「Mac：端子のかたち」と見比べた案の B）。2台以上のときは窓の高さを広げ、画面に収まらなければ中を送れるようにする。文言の場所は先に取っておき、出ても配置がずれないようにする。色は `data-platform` ごとのテーマの値だけを使う。書体は `@fontsource/ibm-plex-sans-jp`（400・600）。動きを減らす設定では、光り方の動きを止める。ダークの色を決め、文字と背景の明るさの比が 4.5:1 以上あることを確かめて `DESIGN.md` に書き足す
- [ ] **Step 4:** `bun run tauri dev` で、ライトとダークの両方を画面の写しで確かめる
- [ ] **Step 5:** 全部のチェックを通し、`feat: add the input panel` でコミットする

### Task 8: 設定の画面

**Files:**

- Create: `src/settings/Settings.tsx`、`src/settings/ShortcutField.tsx`
- Modify: `src/lib/shortcut.ts`、`src/App.tsx`
- Test: `src/settings/Settings.test.tsx`、`src/lib/shortcut.test.ts`

**Interfaces:**

- Consumes: Task 7 の `Backend`、`formatShortcut`
- Produces: `readShortcut(e: KeyboardEvent): { accelerator: string } | { error: "needsModifier" } | null`（修飾キーだけのときは `null`）。`e.code` を使い、並びは Control・Alt・Shift・Super

- [ ] **Step 1:** 落ちるテストを書く
  - `readShortcut`：Control と Alt と `Digit1` で `Control+Alt+Digit1`。`KeyA` だけ、Shift と `KeyA` は `needsModifier`。Control だけは `null`
  - `connectedMonitors()` の機種ごとに見出しを付けて並べる。つながっていない機種は出さない。`window-opened` のたびに調べ直す。1台もないときは、パネルと同じ文言と「もう一度探す」を出す
  - つながっている2台で同じ組み合わせを使っているときは、両方の欄の下に「もう1台のモニターと同じです。両方つないでいる間は使えません」と出す
  - 欄を押すと `setShortcutsPaused(true)` の後に「キーを押してください」と出る。キーを押すと `setShortcut` が呼ばれ、`setShortcutsPaused(false)` に戻る
  - 記録中の Esc と、欄の外への移動では、何も変えずに再開する。画面が消えるときも再開する
  - 「消す」で `setShortcut(target, null)`
  - 失敗の文言：`needsModifier` は「Control・Option・Command のどれかと組み合わせてください」（Windows は「Ctrl・Alt・Win のどれかと組み合わせてください」）、`duplicate` は「このモニターのほかの入力で使っています」、`inUse` は「登録できません。ほかのアプリが使っているか、使えないキーです」、`invalid` は「この組み合わせは使えません」、`saveFailed` は「設定を保存できませんでした」。その端子の欄の下に出し、前の組み合わせは残す
  - 起動のときから重なっている端子は、開いたときに `inUse` の文言が出ている
- [ ] **Step 2:** 落ちるのを確かめ、作って通す
- [ ] **Step 3:** `bun run tauri dev` で確かめる：記録中に `⌃⌥1` を押しても切り替わらずに記録されること、記録の途中で窓を閉じた後もショートカットが効くこと、変えた値が開き直しても残ること
- [ ] **Step 4:** 全部のチェックを通し、`feat: add shortcut settings` でコミットする

### Task 9: 実機での確認と、第1部のプルリクエスト

**Files:**

- Modify: `README.md`、`CLAUDE.md`、`AGENTS.md`、設計書の「実機での確認」

- [x] **Step 0:** 第1部は、確かめ終えた 45GX950A-B だけで仕上げる。残りの3機種は #4・#5・#6 で確かめてから足す（2026-12-20、持ち主が選んだ）
- [x] **Step 1:** `bun run tauri build` で作り、この Mac の「アプリケーション」に入れる。入れてよいかを先に持ち主に聞く
- [x] **Step 2:** 持ち主と確かめる（結果は設計書の「作ったアプリでの確認」。残った項目は [#7](https://github.com/yamarag/display-control/issues/7)）：45GX950A-B の全部のボタン、Windows が映っているときの `⌃⌥1` での引き寄せ、連打しても暗くなるのが1回だけ、モニターを抜いたときの文言とつなぎ直した後の切り替え、ログインし直した後の自動起動、「終了」
- [x] **Step 3:** `README.md` に使い方・入れ方を書き、「雛形から作った後にやること」の節を消す。`CLAUDE.md` に、Tauri と実機の試験の節を足す。`AGENTS.md` に、P1 の観点として「実機で確かめていない命令や値を機種の表に足す変更、表にないモニターに送りうる変更」を足す。結果を設計書に書く
- [x] **Step 4:** 全部のチェックを通してコミットする。`codex review --base main` を1回行い、指摘を1件ずつ判断する
- [ ] **Step 5:** 最終レビューを行い、直すものを直す。プッシュして CI を確かめ、`CLAUDE.md` の決まりに沿ってプルリクエストを作り、Codex の自動レビューに対応する。マージは持ち主の依頼を待つ

---

## 第2部：Windows に対応する

### Task 10: Windows の送り方と CI

**Files:**

- Create: `src-tauri/src/monitor/nvapi.rs`
- Modify: `src-tauri/src/monitor/mod.rs`、`src-tauri/Cargo.toml`（Windows だけの依存に `libloading` と `windows-sys`）、`.github/workflows/ci.yml`

**Interfaces:**

- Consumes: `MonitorLink`、`switch_packet`、`identify`
- Produces: `NvapiLink`。Windows の `platform_link()` で、`CombinedLink` の `ddc` に使う

- [x] **Step 1:** `ci.yml` の共通ワークフローを、shared-workflows の新しい版に全部そろえる。`rust` を Linux・Mac・Windows の3つで呼ぶ（入力値の名前はその版の README に合わせる）。プッシュして3つとも通るまで直す
- [x] **Step 2:** 構造体の形の落ちるテストを書く（64ビット）：`NvI2cInfoV3` は 64 バイトで `version` は `64 | 3 << 16`、`NvEdidV3` は 272 バイトで `version` は `272 | 3 << 16`。CI の Windows で落ちるのを確かめる
- [x] **Step 3:** `NvapiLink` を作る。探すとき（`connected`）は、`QueryDisplayConfig` で使っている画面を並べ、`DisplayConfigGetDeviceInfo` の製造元と型番の数字を機種の表と照らし合わせるだけにし、NVAPI を使わない（2026-12-22、持ち主が選んだ）。送るときは、先に同じ方法で1台だけ見つかることを確かめてから、確認用のスクリプトで動いた次の手順で送る
  1. `nvapi64.dll` を読み込み、`nvapi_QueryInterface` で関数を得る：`Initialize` `0x0150E828`、`EnumPhysicalGPUs` `0xE5AC921F`、`GPU_GetConnectedOutputs` `0x1730BFC9`、`GPU_GetEDID` `0x37D32E69`、`I2CWrite` `0xE812EB07`
  2. つながっている出力を1ビットずつ見て、EDID の先頭128バイトから `identify` で機種を見分ける
  3. `I2CWrite` を1回呼ぶ：`isDdcPort` 1、`devAddress` `0x6E`、`regAddress` は命令の1バイト目（送り元）で `regAddrSize` 1、`data` は残りの6バイト、`speed` `0xFFFF`、`speedKhz` 0、`isPortIdSet` 0
  4. DLL がない、または関数が得られないときは `Unsupported`。モニターがなければ `MonitorNotFound`、同じ機種が2台なら `SameModelTwice`。書き込みの失敗は `SendFailed`
- [x] **Step 4:** 全部のチェックと CI を通し、`feat: switch the monitor from Windows with NVAPI` でコミットする

### Task 11: Windows の見た目

**Files:**

- Modify: `src/panel/Panel.tsx`、`src/styles.css`、`src/main.tsx`
- Test: `src/panel/Panel.test.tsx`、`src/settings/Settings.test.tsx`

- [x] **Step 1:** パネルと設定のテストを、`platform` が `mac` と `windows` の両方で走るようにする（`describe.each`）。Windows では、設定への入り口が「設定」、ショートカットが `Ctrl+Alt+1` の形になることを足す。落ちるのを確かめる
- [x] **Step 2:** `DESIGN.md` の「Windows：有機 EL の黒」と見比べた案の C のとおりに作る。OS がライトでも黒のまま。2台以上のときは、弧を台数分の段にする。書体は `@fontsource/murecho`（300・500・700）で、使う OS の書体だけを読み込む
- [x] **Step 3:** 開発中だけ `?platform=windows` で見た目を替えられるようにし（`import.meta.env.DEV` のときだけ）、この Mac で画面の写しを撮って確かめる。文字と背景の明るさの比が 4.5:1 以上あることも確かめる
- [x] **Step 4:** 全部のチェックを通し、`feat: add the Windows look` でコミットする

### Task 12: Windows の実機での確認と、第2部のプルリクエスト

- [x] **Step 1:** `ci.yml` に `windows-installer` のジョブを足す。手で動かしたとき（`github.event_name == 'workflow_dispatch'`）だけ、`windows-latest` で `bun run tauri build --bundles nsis` を行い、インストーラーを30日間の成果物として置く。権限は `contents: read` だけ、アクションは SHA で固定する。`ci.yml` は main にあり手で動かせるので、マージの前でも `gh workflow run ci.yml --ref <ブランチ>` で作れる。ダウンロードと入れ方（署名がないための警告の進め方も）を `README.md` に書く
- [x] **Step 2:** 持ち主にお願いする確認を、このリポジトリのイシューにする：入れ方、全部のボタン、Mac が映っているときの `Ctrl+Alt+2` での引き寄せ、連打、パネルの位置、見た目、自動起動、「終了」
- [ ] **Step 3:** 結果を受けて直し、設計書に書く。`codex review --base main` を1回行い、最終レビューの後、Task 9 の Step 5 と同じ手順でプルリクエストを作る
