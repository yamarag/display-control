# リリースと自動更新（Mac 版） 実装計画

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `v0.1.0` の形のタグから Mac 版の下書きリリースを作り、公開した版へアプリの中から更新できるようにする。

**Architecture:** 更新の状態は Rust（`updates.rs`）が1つだけ持ち、パネルと設定の窓はコマンドとイベントで受け取る。リリースは「確かめる」「OS ごとにビルド」「`latest.json` を作る」「下書きを置く」の4つの仕事に分けた `workflow_call` のワークフローで作り、判断は `scripts/release/` のテストできる関数に置く。

**Tech Stack:** Tauri 2.13、`tauri-plugin-updater` 2系、React 19、TypeScript、Vitest、Bun、GitHub Actions

**Spec:** `docs/superpowers/specs/2026-12-18-display-control-design.md` の「リリースと自動更新」（見本は `2026-12-22-update-notice-mockups.html` の A）

## 進め方

- ブランチは `auto-update`（main から。`windows-support` とそのフォルダには触らない）。プルリクエストは最後に1つ作る。途中では作らない
- 両方のブランチが触るファイル（`tauri.conf.json`、`Panel.tsx`、`lib.rs`、`README.md`、`CLAUDE.md`）は、足す行を最小にする。`ci.yml` は変えない。画面の部品とテストは新しいファイルに置く
- 持ち主の準備は [#10](https://github.com/yamarag/display-control/issues/10)、公開した版での確認は [#11](https://github.com/yamarag/display-control/issues/11)。公開鍵は #10 で受け取って `tauri.conf.json` に入れる。タグを付けるのは持ち主の依頼を受けてから

## Global Constraints

- 更新は勝手に入れない。自動の確認の失敗は画面に出さない
- 確かめる時期：起動の30秒後、その後は最後の成功から24時間ごと。失敗したら1時間後。開発用の起動では自動で確かめない
- 更新情報の場所：`https://github.com/yamarag/display-control/releases/latest/download/latest.json`
- 配るファイル：`display-control_<版>_universal.app.tar.gz`、その `.sig`、`latest.json`（`darwin-x86_64` と `darwin-aarch64` に同じファイル）
- 版の番号は `src-tauri/Cargo.toml` だけに書く。`requireSignedVersion` は `true`。`createUpdaterArtifacts` はリリースのビルドだけで `true`
- 秘密鍵を渡すのはビルドの仕事だけ、`contents: write` は下書きを置く仕事だけ。他人のアクションは SHA で固定する。秘密情報は `release` の環境だけに置く
- 再利用するワークフローに、アプリの名前を直接書かない
- 文言：「新しい版 0.2.0」「更新する」「あとで」「更新しています…」「更新できませんでした」「もう一度」「バージョン 0.1.0」「更新を確かめる」「確かめています…」「最新の版です」「確かめられませんでした」
- 道具の版は変えない。テストは `bun run test --run`。モニターに命令を送る操作はしない

## Review Focus

- 確認の途中で「更新する」を押す、「更新する」を2回押す → 入れ替えは1回だけ（Task 1）
- Mac の時計が戻る、長く眠る → 確認が止まり続けない（Task 1）
- パネルを開いている間に新しい版が見つかる → 開いている間は行が増えず、次に開くと出る（Task 2）
- 更新に失敗した後 → 行が残り、もう一度押せる。切り替えも使える（Task 2）
- 別の鍵で署名した、または別の版の署名が付いたファイル → 下書きを作る前に止まる（Task 3）

---

### Task 1: 更新の状態と確認（Rust）

**Files:** Create `src-tauri/src/updates.rs`。Modify `src-tauri/Cargo.toml`（`tauri-plugin-updater = "2"`）、`src-tauri/Cargo.lock`、`src-tauri/src/lib.rs`、`src-tauri/tauri.conf.json`

**Interfaces — Produces:**

```rust
pub enum Phase { Idle, Checking, Installing }              // "idle" | "checking" | "installing"
pub enum UpdateProblem { CheckFailed, InstallFailed }      // "checkFailed" | "installFailed"
pub struct UpdateState { pub current_version: String, pub new_version: Option<String>,
                         pub dismissed: bool, pub phase: Phase, pub problem: Option<UpdateProblem> } // camelCase
pub struct UpdateBook<U: Clone>
  fn new(current_version: String) -> Self
  fn state(&self) -> UpdateState
  fn begin_check(&mut self, by_owner: bool) -> bool        // false なら確かめない
  fn finish_check(&mut self, by_owner: bool, found: Result<Option<(String, U)>, ()>)
  fn dismiss(&mut self)
  fn begin_install(&mut self) -> Option<U>
  fn install_failed(&mut self)
pub fn is_due(last_success: Option<SystemTime>, now: SystemTime) -> bool
```

コマンド：`get_update_state`、`check_for_update`、`install_update`、`dismiss_update`（どれも引数なし。最初のものだけ `UpdateState` を返す）。状態が変わるたびに、全部の窓へ `update-changed`（中身は `UpdateState`）。

- [ ] **Step 1: 失敗するテストを書く**（`updates.rs` の中。`UpdateBook<u8>` で）
  - `a_new_version_is_offered_until_dismissed`：見つけると `new_version == Some("0.2.0")`・`dismissed == false`、`dismiss` で `true`。その後もっと新しい `0.3.0` を見つけても `true` のまま
  - `a_silent_check_shows_neither_progress_nor_failure`：`begin_check(false)` の後も `Idle`、`Err(())` で終えても `problem == None`
  - `the_owners_check_shows_progress_and_failure`：`Checking` → `Err(())` で `Idle` と `CheckFailed`、次の `begin_check(true)` で `problem == None`
  - `a_failed_check_keeps_the_version_found_before`
  - `a_version_that_was_withdrawn_is_no_longer_offered`：`Ok(None)` で `new_version == None`
  - `installs_only_once`：`begin_install()` は1回目が `Some`、2回目が `None`。新しい版がなければ `None`
  - `a_check_that_ends_during_the_install_changes_nothing`：`Installing` の間の `finish_check` は状態を変えない。`begin_check` は `false`
  - `a_failed_install_can_be_tried_again`：`install_failed()` で `Idle`・`InstallFailed`・`new_version` は残る。もう一度 `begin_install()` が `Some`
  - `checks_once_a_day`：`None` → true、23時間 → false、24時間 → true、時計が戻って `last_success` が未来 → true
  - `the_state_has_the_shape_the_windows_expect`：JSON が `{"currentVersion":"0.1.0","newVersion":null,"dismissed":false,"phase":"idle","problem":null}`
- [ ] **Step 2: 落ちるのを確かめる** `mise exec -- cargo test --manifest-path src-tauri/Cargo.toml updates` → コンパイルで失敗
- [ ] **Step 3: 実装する**
  - 自動の確認は専用のスレッドで行う。30秒待ち、その後は1時間ごとに `is_due` を見る（Mac が眠った時間も数えるよう `SystemTime` で比べる）。`cfg!(debug_assertions)` か `tauri::is_dev()` なら始めない
  - 確認は30秒、取得は10分で打ち切る。失敗の理由は標準エラーに出す
  - 入れ替えられたら `AppHandle::request_restart`（`single-instance` のソケットも片づけられる）
  - `tauri.conf.json`：`version` の行を消す。`bundle` の `targets` の次に `"macOS": { "signingIdentity": "-" }`。末尾に `plugins.updater`（`endpoints`、`requireSignedVersion`、`pubkey`。公開鍵を受け取るまで `pubkey` は空）
- [ ] **Step 4: 通るのを確かめる** `cargo test`・`cargo clippy --all-targets -- -D warnings`・`cargo fmt --check`。`mise exec -- bun run tauri build --bundles app` が鍵なしで通り、できたアプリの版が `0.1.0`、`codesign -dv` が `Signature=adhoc`
- [ ] **Step 5: コミット** `feat: check for updates and install them`

### Task 2: パネルと設定の表示

**Files:** Create `src/lib/useUpdate.ts`、`src/panel/UpdateRow.tsx`、`src/panel/UpdateRow.test.tsx`、`src/settings/VersionRow.tsx`、`src/settings/VersionRow.test.tsx`。Modify `src/lib/backend.ts`、`src/test/fakeBackend.ts`、`src/panel/Panel.tsx`（1行足す）、`src/settings/Settings.tsx`（並べ方と1行）、`DESIGN.md`

**Interfaces — Consumes:** Task 1 のコマンドと `update-changed`。**Produces:**

```ts
interface UpdateState { currentVersion: string; newVersion: string | null; dismissed: boolean;
  phase: "idle" | "checking" | "installing"; problem: "checkFailed" | "installFailed" | null }
// Backend に足す
getUpdateState(): Promise<UpdateState>; checkForUpdate(): Promise<void>; installUpdate(): Promise<void>;
dismissUpdate(): Promise<void>; onUpdateChanged(cb: (s: UpdateState) => void): () => void;
```

- [ ] **Step 1: 失敗するテストを書く**
  - パネル：新しい版がなければ行がない／あれば「新しい版 0.2.0」「あとで」「更新する」／「あとで」済みなら出ない／「更新する」で `installUpdate`、`installing` の間は「更新しています…」だけ／`installFailed` で「更新できませんでした」と「もう一度」／開いている間に届いた新しい版は出さず、`sendWindowOpened` の後に出す／`Panel` の中で、行は「ショートカットを設定…」より後ろにある
  - 設定：「バージョン 0.1.0」と「更新を確かめる」／押すと `checkForUpdate`、`checking` の間は「確かめています…」／確かめて何もなければ「最新の版です」（押す前は出さない。窓を開き直したら消える）／新しい版があれば「あとで」済みでも「新しい版 0.2.0」と「更新する」／`checkFailed` で「確かめられませんでした」／`installing`・`installFailed` はパネルと同じ
- [ ] **Step 2: 落ちるのを確かめる** `mise exec -- bun run test --run`
- [ ] **Step 3: 実装する**。文言の要素は `role="status"`。色はテーマの値だけを使う。設定の行は窓のいちばん下に固定し、並びだけを中で送る
- [ ] **Step 4: 通るのを確かめる** テスト・`lint`・`typecheck`・`build`。作り物の `Backend` でブラウザに出し、ライトとダークで見た目を確かめる
- [ ] **Step 5: コミット** `feat: offer new versions in the panel and the settings`

### Task 3: リリースのスクリプト

**Files:** Create `scripts/release/release.ts`（コマンド）、`scripts/release/lib.ts`（関数）、`tests/scripts/release.test.ts`。Modify `tsconfig.node.json`（`scripts` を足す）

**Interfaces — Produces:**

```ts
cargoVersion(cargoToml: string): string                       // [package] の version
releaseProblem(r: { tag: string; version: string; latest: string | null }): string | null
verifySignature(r: { file: Buffer; signature: string; pubkey: string; version: string }): void  // だめなら throw
platformEntries(platforms: string[], url: string, signature: string): Platforms
updateInfo(version: string, parts: Platforms[]): { version: string; platforms: Platforms }      // 重なりは throw
```

コマンド（`bun scripts/release/release.ts <名前>`）：

- `check --cargo-toml <path> [--tag <tag>] [--latest <tag>]`：版の番号を標準出力に出す。だめなら理由を出して終了コード1
- `collect --file <bundle> --name <asset> --version <v> --platforms <a,b> --base-url <url> --pubkey <key> --out <dir>`：署名を確かめ、英字の名前で `<dir>` に写し、`<asset>.platforms.json` を書く
- `update-info --version <v> --dir <dir>`：`*.platforms.json` を1つの `latest.json` にまとめ、元のファイルを消す

- [ ] **Step 1: 失敗するテストを書く**：番号の読み取り（依存の `version` と間違えない）、タグと番号の違い、形の違い（`v1.0`、`v1.0.0-beta`）、最新より古い・同じ（`0.10.0` は `0.9.0` より新しい）、最初の版（`latest` なし）。署名は、テストの中で作った鍵で、正しいもの・別の鍵・中身の書き換え・別の版・版なしを試す。`collect` と `update-info` を続けて動かし、`latest.json` の中身を確かめる
- [ ] **Step 2: 落ちるのを確かめる**
- [ ] **Step 3: 実装する**。minisign の形式：署名は `Ed25519(BLAKE2b-512(ファイル))`、全体の署名は `Ed25519(署名64バイト ‖ trusted comment)`。鍵の番号8バイトも照らす
- [ ] **Step 4: 通るのを確かめる**。Task 1 のアプリを、使い捨ての鍵と `createUpdaterArtifacts` で作り直し、本物の `.sig` で `collect` が通ることも確かめる
- [ ] **Step 5: コミット** `feat: add the release scripts`

### Task 4: リリースのワークフロー

**Files:** Create `.github/workflows/release.yml`、`.github/workflows/release-tauri.yml`

**Interfaces — Consumes:** Task 3 のコマンド。**Produces:** `release-tauri.yml` の入力値 `name`、`builds`（JSON の一覧。1件は `os`・`target`・`rust-targets`・`bundles`・`file`・`suffix`・`platforms`）、`publish`、`working-directory`、`tauri-directory`。Secrets は `TAURI_SIGNING_PRIVATE_KEY` と `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`

- [ ] **Step 1:** `release.yml`：`v*` のタグと、リリースの部品（2つのワークフローと `scripts/release/**`）を変えたブランチへのプッシュで動く。`publish` はタグのときだけ `true`
- [ ] **Step 2:** `release-tauri.yml`：`check`（タグのコミットが main にあるかも見る）→ `build`（`publish` のときだけ `environment: release`。鍵が空なら止める。練習なら使い捨ての鍵を作る）→ `collect`（`latest.json` を作る。読み取りだけ）→ `draft`（`publish` のときだけ動く。書き込みの権限はここだけ。同じタグの下書きがあれば作り直し、公開済みなら止める）
- [ ] **Step 3:** 練習がプッシュで動いて通ることを確かめる。成果物をダウンロードし、`lipo -archs` が `x86_64 arm64`、`codesign --verify --deep --strict` が通る
- [ ] **Step 4: コミット** `ci: draft a release from a version tag`

### Task 5: 手元で更新を通す

コミットはしない。別の識別名のアプリで、本物の取得・入れ替え・再起動を確かめる。

- [ ] 使い捨ての鍵と `--config` で、識別名 `io.github.yamarag.display-control.update-test`、更新情報の場所を手元のサーバー（`http://127.0.0.1`）にした 0.1.0 と 0.1.1 を作る
- [ ] **先に**その識別名の `settings.json` に `autostartInitialized: true` と、全部の入力の `null` を書く（いまの自動起動の登録とショートカットに触れないため）
- [ ] 0.1.0 を開き、設定の窓から更新する。0.1.1 で開き直し、`settings.json` が残ることを確かめる。入力のボタンは押さない
- [ ] 署名の合わないファイルでは「更新できませんでした」になり、0.1.0 のまま動くことを確かめる
- [ ] アプリ、識別名のフォルダ、サーバーを片づける

### Task 6: 文書とレビュー、プルリクエスト

**Files:** Modify `README.md`、`CLAUDE.md`、`AGENTS.md`、設計書（変わったところ）

- [ ] README：リリースから入れる手順、開く許可、更新のしかた、リリースの出し方。CLAUDE.md：番号の上げ方とリリースの決まり
- [ ] 公開鍵を受け取っていれば `tauri.conf.json` に入れる
- [ ] 全部のチェック（README の「手元でのチェック」）
- [ ] `codex review --base main` を1回行い、指摘に1件ずつ対応する
- [ ] Claude の最終レビュー
- [ ] プッシュして CI を確かめ、プルリクエストを作る。Codex の自動レビューに対応し、main とのコンフリクトがないことを確かめる
