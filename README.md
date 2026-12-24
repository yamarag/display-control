# display-control

外部モニターの入力（USB-C・DisplayPort・HDMI）を、モニターのボタンを使わずに PC から切り替えるアプリ。メニューバーに常駐し、パネルのボタンかショートカットで切り替える。別の PC が映っているモニターも、自分の方へ切り替えられる。Intel の Mac と、NVIDIA のグラフィックスを使う Windows 11 で動く。

- 設計書：`docs/superpowers/specs/`（中身の正本）
- 実装計画：`docs/superpowers/plans/`

## 使えるモニターと PC

切り替えの命令は機種ごとに違うので、実機で確かめた機種だけを表（`src-tauri/src/monitor/models.rs`）に入れている。表にないモニターには何も送らない。

| モニター                | 状態                                                                                                                                 |
| ----------------------- | ------------------------------------------------------------------------------------------------------------------------------------ |
| LG UltraGear 45GX950A-B | 使える（HDMI 2 は、機器をつないで映るところまでは確かめていない）                                                                    |
| LG UltraGear 45GX950B-B | これから確かめて足す（[#4](https://github.com/yamarag/display-control/issues/4)）                                                    |
| EIZO FlexScan EV2785    | これから確かめて足す（[#5](https://github.com/yamarag/display-control/issues/5)）。モニターの USB-C につないだ PC からだけ切り替える |
| LG 43UD79T-B            | これから確かめて足す（[#6](https://github.com/yamarag/display-control/issues/6)）                                                    |

| PC                   | 状態                                                                                                                                                                          |
| -------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Intel の Mac         | 使える                                                                                                                                                                        |
| Windows 11（NVIDIA） | 使える（DisplayPort で確かめた。USB-C は [#16](https://github.com/yamarag/display-control/issues/16) で確かめる）。モニターを NVIDIA のグラフィックスボードにつないだときだけ |
| Apple シリコンの Mac | 送り方を確かめてから足す（[#3](https://github.com/yamarag/display-control/issues/3)）                                                                                         |

## 使い方

- メニューバーのアイコンを押すと、つながっているモニターの入力がボタンで並ぶ。押すと、その入力に切り替える命令を送る。送れたら、そのボタンが光る
- Windows では、モニターを NVIDIA のグラフィックスボードの端子につなぐ。内蔵グラフィックスの端子からは切り替えられない（USB で命令を送る EV2785 を除く）
- ショートカットは、最初は表の順に `⌃⌥1`、`⌃⌥2`、…（Windows は `Ctrl+Alt+1`、`Ctrl+Alt+2`、…）。パネルの「ショートカットを設定…」（Windows は「設定」）で変えられる
- 違う機種には同じショートカットを使える。押したときに、つながっている方のモニターに送る
- ほかのアプリが同じショートカットを使っていても、Mac では分からず、押すと両方が反応する。そのときは、どちらかを別のキーに変える
- 今どの入力が映っているかは表示しない。モニターから正しく読み取れないため
- アイコンを右クリックして「終了」で終わる

インストールしたアプリは、最初の起動でログイン時の自動起動を登録する。止めるときは、Mac はシステム設定の「ログイン項目」、Windows は設定の「アプリ」→「スタートアップ」で外す。

## Intel の Mac に入れる

1. [最新のリリース](https://github.com/yamarag/display-control/releases/latest)から `display-control_<版>_universal.app.tar.gz` をダウンロードして開く
2. 出てきた「ディスプレイ切り替え」を「アプリケーション」に入れる。前の版が入っていれば、終了してから置き換える
3. 「アプリケーション」の中から開く。Apple の正式な署名がないので、最初は止められる。「システム設定」の「プライバシーとセキュリティ」で「このまま開く」を選ぶ

最初の起動は、そのときの場所をログイン時の自動起動に登録し、後から直さない。別の場所で開くと、その場所が登録される。

自分で作るときは、「手元で動かす」の準備をしてから次を実行する。`src-tauri/target/release/bundle/macos/` に `.app` ができる。

```bash
bun run tauri build --bundles app
```

## Windows に入れる

1. [最新のリリース](https://github.com/yamarag/display-control/releases/latest)から `display-control_<版>_x64-setup.exe` をダウンロードして開く。前の版が入っていれば、上書きされる。「インストールする前にアンインストールする」のままでも、設定と自動起動は残る（「アプリケーションデータを削除する」にはチェックを入れない）
2. 署名がないので「Windows によって PC が保護されました」と出る。「詳細情報」→「実行」で進める
3. 入れ終わったら開く。アイコンはタスクトレイに出る。見えないときは「∧」の中にあるので、タスクバーへドラッグしておく

消すときは、設定の「アプリ」→「インストールされているアプリ」から。自動起動の登録も消える。入れ直すと、自動起動はオンに戻る。

リリースする前の版を試すときは、CI でインストーラーを作る。終わった回のページの「Artifacts」から `windows-installer` をダウンロードする（GitHub へのログインが要る。30日で消える）。

```bash
gh workflow run ci.yml --ref <ブランチ>
```

## 更新

起動の少し後と、その後は1日に1回、新しい版があるかを GitHub に確かめる。あれば、パネルのいちばん下に「新しい版」の行が出る。

- 「更新する」を押すと、ダウンロードして入れ替え、アプリが開き直る。押すまでは何も入れない。Windows では、入れ替えの間、アプリが閉じてインストーラーの進み具合が出る
- 「あとで」を押すと、次にアプリを起動するまでパネルに出さない
- 設定の窓のいちばん下で、今の版の番号を見たり、「更新を確かめる」を押してすぐに確かめたりできる
- 標準ユーザーの Mac など、入れ替えに管理者の許可が要るときは、パスワードの入力を求められる。その画面を閉じるまで、入力の切り替えは使えない見込み

## リポジトリの中身

| 場所                            | 中身                                                                                                                                                                                                             |
| ------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `CLAUDE.md`、`AGENTS.md`        | AIエージェントへの指示と、Codex（自動レビュー）が読むレビューの観点                                                                                                                                              |
| `DESIGN.md`                     | デザインの決め方と、このアプリの決まり。画面を作るときに読む                                                                                                                                                     |
| `.claude/`                      | Claude Code の設定とフック（秘密情報のファイルとロックファイルの編集、`bun test` を止める。編集後に Prettier で整える）                                                                                          |
| `.githooks/`、`scripts/`        | コミットの前に gitleaks で秘密情報を調べる git のフック（`bun install` で登録）、worktree の準備（`setup-worktree.sh`）                                                                                          |
| `src/`                          | 画面（React・TypeScript・Vite・Tailwind）。窓は `panel` と `settings` の2つで、`App` が窓の名前に合う画面を出す。画面のテストは隣の `*.test.tsx`                                                                 |
| `src-tauri/`                    | Tauri 2 の Rust 側（クレート `display-control`、ライブラリ `display_control_lib`）。窓・アイコン・権限の設定は `tauri.conf.json` と `capabilities/`                                                              |
| `tests/scripts/`                | フックとスクリプトのテスト                                                                                                                                                                                       |
| `.github/workflows/ci.yml`      | [shared-workflows](https://github.com/yamarag/shared-workflows) の `web`・`secrets`・`rust`（Linux・Mac・Windows）を呼ぶ。手で動かすと、Windows 用のインストーラーも作る。ほかのジョブは技術を足したら有効にする |
| `scripts/release/`              | リリースのワークフローが使うスクリプト（版の番号とタグ、署名の確かめ、更新情報 `latest.json` の作成）                                                                                                            |
| `.github/workflows/release.yml` | タグからリリースの下書きを作る。中身は、ほかのアプリでも使える形の `release-tauri.yml`                                                                                                                           |
| `.github/dependabot.yml`        | GitHub Actions（shared-workflows のバージョンを含む）を月1回更新する                                                                                                                                             |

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

## リリースを出す

最初に一度だけ、署名の鍵などの準備が要る（[#10](https://github.com/yamarag/display-control/issues/10)）。

1. `src-tauri/Cargo.toml` の `version` を上げ、`mise exec -- cargo check --manifest-path src-tauri/Cargo.toml` で `Cargo.lock` も直して、main に入れる。版の番号はここだけにある
2. main のそのコミットに、同じ番号のタグ（`v0.2.0` など）を付けてプッシュする
3. CI がビルドと署名をして、GitHub Releases に下書きを作る
4. 下書きを確かめて公開する。公開すると、入れてあるアプリに更新が届く

付けたタグは直さない。間違えたら次の番号を出す。
