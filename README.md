# display-control

外部モニターの入力（USB-C・DisplayPort・HDMI）を、モニターのボタンを使わずに PC から切り替えるアプリ。メニューバーに常駐し、パネルのボタンかショートカットで切り替える。別の PC が映っているモニターも、自分の方へ切り替えられる。Intel の Mac と、NVIDIA のグラフィックスを使う Windows 11 で動く。

- 設計書：`docs/superpowers/specs/`（中身の正本）
- 実装計画：`docs/superpowers/plans/`

## 使えるモニターと PC

切り替えの命令は機種ごとに違うので、実機で確かめた機種だけを表（`src-tauri/src/monitor/models.rs`）に入れている。表にないモニターには何も送らない。

| モニター                | 状態                                                                                                                                 |
| ----------------------- | ------------------------------------------------------------------------------------------------------------------------------------ |
| LG UltraGear 45GX950A-B | 使える（HDMI 2 だけは実機で確かめていない）                                                                                          |
| LG UltraGear 45GX950B-B | これから確かめて足す（[#4](https://github.com/yamarag/display-control/issues/4)）                                                    |
| EIZO FlexScan EV2785    | これから確かめて足す（[#5](https://github.com/yamarag/display-control/issues/5)）。モニターの USB-C につないだ PC からだけ切り替える |
| LG 43UD79T-B            | これから確かめて足す（[#6](https://github.com/yamarag/display-control/issues/6)）                                                    |

| PC                   | 状態                                                                                  |
| -------------------- | ------------------------------------------------------------------------------------- |
| Intel の Mac         | 使える                                                                                |
| Windows 11（NVIDIA） | 実機で確かめているところ。モニターを NVIDIA のグラフィックスボードにつないだときだけ  |
| Apple シリコンの Mac | 送り方を確かめてから足す（[#3](https://github.com/yamarag/display-control/issues/3)） |

## 使い方

- メニューバーのアイコンを押すと、つながっているモニターの入力がボタンで並ぶ。押すと、その入力に切り替える命令を送る。送れたら、そのボタンが光る
- ショートカットは、最初は表の順に `⌃⌥1`、`⌃⌥2`、…（Windows は `Ctrl+Alt+1`、`Ctrl+Alt+2`、…）。パネルの「ショートカットを設定…」（Windows は「設定」）で変えられる
- 違う機種には同じショートカットを使える。押したときに、つながっている方のモニターに送る
- ほかのアプリが同じショートカットを使っていても、Mac では分からず、押すと両方が反応する。そのときは、どちらかを別のキーに変える
- 今どの入力が映っているかは表示しない。モニターから正しく読み取れないため
- アイコンを右クリックして「終了」で終わる

インストールしたアプリは、最初の起動でログイン時の自動起動を登録する。止めるときは、Mac はシステム設定の「ログイン項目」、Windows は設定の「アプリ」→「スタートアップ」で外す。

## Intel の Mac に入れる

「手元で動かす」の準備をしてから作る。

```bash
bun run tauri build --bundles app
```

`src-tauri/target/release/bundle/macos/` にできた `.app` を「アプリケーション」に入れてから、最初に開く。最初の起動は、そのときの場所をログイン時の自動起動に登録し、後から直さない。別の場所で開くと、その場所が登録される。

## Windows に入れる

インストーラーは CI で作る。GitHub の Actions の画面で「CI」を手で動かすか（Run workflow）、次を実行する。

```bash
gh workflow run ci.yml --ref main
```

1. 終わった回のページを開き、下の「Artifacts」から `windows-installer` をダウンロードする（GitHub へのログインが要る。30日で消える）
2. zip を展開し、中の `.exe` を開く
3. 署名がないので「Windows によって PC が保護されました」と出る。「詳細情報」→「実行」で進める
4. 入れ終わったら開く。アイコンはタスクトレイに出る。見えないときは「∧」の中にあるので、タスクバーへドラッグしておく

新しい版は、同じ手順で上書きして入れる。消すときは、設定の「アプリ」→「インストールされているアプリ」から。

## リポジトリの中身

| 場所                       | 中身                                                                                                                                                                                                             |
| -------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `CLAUDE.md`、`AGENTS.md`   | AIエージェントへの指示と、Codex（自動レビュー）が読むレビューの観点                                                                                                                                              |
| `DESIGN.md`                | デザインの決め方と、このアプリの決まり。画面を作るときに読む                                                                                                                                                     |
| `.claude/`                 | Claude Code の設定とフック（秘密情報のファイルとロックファイルの編集、`bun test` を止める。編集後に Prettier で整える）                                                                                          |
| `.githooks/`、`scripts/`   | コミットの前に gitleaks で秘密情報を調べる git のフック（`bun install` で登録）、worktree の準備（`setup-worktree.sh`）                                                                                          |
| `src/`                     | 画面（React・TypeScript・Vite・Tailwind）。窓は `panel` と `settings` の2つで、`App` が窓の名前に合う画面を出す。画面のテストは隣の `*.test.tsx`                                                                 |
| `src-tauri/`               | Tauri 2 の Rust 側（クレート `display-control`、ライブラリ `display_control_lib`）。窓・アイコン・権限の設定は `tauri.conf.json` と `capabilities/`                                                              |
| `tests/scripts/`           | フックとスクリプトのテスト                                                                                                                                                                                       |
| `.github/workflows/ci.yml` | [shared-workflows](https://github.com/yamarag/shared-workflows) の `web`・`secrets`・`rust`（Linux・Mac・Windows）を呼ぶ。手で動かすと、Windows 用のインストーラーも作る。ほかのジョブは技術を足したら有効にする |
| `.github/dependabot.yml`   | GitHub Actions（shared-workflows のバージョンを含む）を月1回更新する                                                                                                                                             |

技術を足したら、この表に足す。

## 手元で動かす

[mise](https://mise.jdx.dev/) を入れてから、リポジトリ直下で次を実行する。`mise.toml` のバージョンの道具が入り、`bun install` はコミットの前に gitleaks で秘密情報を調べる git のフック（`.githooks/pre-commit`）も登録する。

```bash
mise trust
mise install
bun install
```

別の worktree で作業するときは、代わりに最初に `scripts/setup-worktree.sh` を実行する（メインの worktree から `.env.local` をコピーし、ツールと依存を入れる）。

## 手元でのチェック

CI と同じことを手元で行う。技術を足したら、ここに足す。

```bash
bun run lint
bun run typecheck
bun run test --run
bun run build
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```

Cargo は `mise exec -- cargo ...` で動かす（Rust の版は `mise.toml`）。開発用の起動は `bun run tauri dev`。

実機のモニターに命令を送る試験は、ふだんは走らない（`#[ignore]`）。走らせ方と注意は `CLAUDE.md` の「Tauri と実機の試験」にある。
