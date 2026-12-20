# display-control

PC から DDC/CI で外部モニターを操作するアプリ。最初の版は、モニターの入力（HDMI・DisplayPort など）の切り替えが中心。Intel の Mac・Apple シリコンの Mac・Windows 11 で使う。

いまは土台（Tauri と React）ができたところで、画面と機能はこれから足す。

- 設計書：`docs/superpowers/specs/`（最初の設計で書く）
- 実装計画：`docs/superpowers/plans/`

| 場所                       | 中身                                                                                                                                                |
| -------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------- |
| `CLAUDE.md`、`AGENTS.md`   | AIエージェントへの指示と、Codex（自動レビュー）が読むレビューの観点                                                                                 |
| `DESIGN.md`                | デザインの決め方と、このアプリの決まり。画面を作るときに読む                                                                                        |
| `.claude/`                 | Claude Code の設定とフック（秘密情報のファイルとロックファイルの編集、`bun test` を止める。編集後に Prettier で整える）                             |
| `.githooks/`、`scripts/`   | コミットの前に gitleaks で秘密情報を調べる git のフック（`bun install` で登録）、worktree の準備（`setup-worktree.sh`）                             |
| `src/`                     | 画面（React・TypeScript・Vite・Tailwind）。窓は `panel` と `settings` の2つで、`App` が窓の名前に合う画面を出す。画面のテストは隣の `*.test.tsx`    |
| `src-tauri/`               | Tauri 2 の Rust 側（クレート `display-control`、ライブラリ `display_control_lib`）。窓・アイコン・権限の設定は `tauri.conf.json` と `capabilities/` |
| `tests/scripts/`           | フックとスクリプトのテスト                                                                                                                          |
| `.github/workflows/ci.yml` | [shared-workflows](https://github.com/yamarag/shared-workflows) の `web`・`secrets`・`rust` を呼ぶ。ほかのジョブは技術を足したら有効にする          |
| `.github/dependabot.yml`   | GitHub Actions（shared-workflows のバージョンを含む）を月1回更新する                                                                                |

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

## 雛形から作った後にやること

このアプリの最初のセッションで、上から順に行う。終わったら、この節は消してよい。

1. このリポジトリを作ったときに済んでいること（ここでは何もしない）：リポジトリの作成、GitHub の設定（プルリクエストを共同作業者だけに、作業ブランチの自動削除、Dependabot alerts）、雛形の中身の取り込み
2. ツールと依存を入れる（上の「手元で動かす」）
3. 名前を置き換える：`package.json` の `name`、この README の見出しと説明
4. 持ち主に頼む作業をイシューにする：ChatGPT のコードレビューの設定で、このリポジトリを自動レビューの対象に加える（ChatGPT と GitHub の連携でアクセスを許すリポジトリを絞っているときは、そこにも加える）
5. 設計する：superpowers の進め方で、目的、画面の技術、データの置き場所（Supabase など）、中継役の要否、デザインを決め、設計書に書く。デザインは `DESIGN.md` の決め方（frontend-design の方針）に沿い、決まりを `DESIGN.md` に書く
6. Tauri を足す
   - 一時フォルダで、公式の作り方（`bun create tauri-app`。画面は選んだ技術のテンプレート、パッケージ管理は Bun）で作る
   - `src/`・`src-tauri/`・`index.html`・画面の設定ファイル（`vite.config.ts`、画面用の `tsconfig` など）と、`package.json` の依存・スクリプトを取り込む。`package.json` のスクリプト名（`lint`・`typecheck`・`test`・`build`）は CI が使うので変えず、`build` を本物のビルドにする
   - `tsconfig.json`・`eslint.config.js`・`vitest.config.ts` は、今の Node.js 用の設定（フックとテスト）を残して、画面用の設定を足す。`typecheck`（と `build` の中の型チェック）が画面のコードも調べるようにする（例：ルートの `tsconfig.json` から画面用と Node.js 用の設定を参照し、`tsc -b` で両方を調べる。game-collection が見本）。ESLint の対象（今は `**/*.ts`）と vitest の `include`（今は `tests/**/*.test.ts`）にも、画面のコード（`src/`、`.tsx`）を足す。足さないと、CI が通っても画面のコードが調べられない
   - `mise.toml` に Rust（`components = "rustfmt,clippy"`）を足し、`.github/workflows/ci.yml` の `rust` を有効にする（`tauri.conf.json` の `frontendDist` は `bun run build` の出力を指す）
   - `CLAUDE.md` の冒頭とテストの表（Rust）、この README の表とチェックを直す
7. Supabase・中継役を足すとき：shared-workflows の README の「呼ぶ側の約束」に合わせ、game-collection（`supabase/`・`tests/integration/`・`relay/`、`CLAUDE.md` の「Supabase」「中継役」の節）を見本にする
   - `mise.toml`（Supabase CLI）、`.github/workflows/ci.yml` のジョブ（`supabase`・`worker`）、`package.json`（`test:integration`、`workspaces`）、`.env.example`
   - 中継役なら、`scripts/setup-worktree.sh` に `relay/.dev.vars` のコピーを足し、`tests/scripts/setup-worktree.test.ts` も直す
   - `CLAUDE.md` の節とテストの表、この README の表とチェック
8. このアプリならではのレビューの観点があれば、`AGENTS.md` の `## Code Review Rules` に足す（足し方は `CLAUDE.md` の「レビューの観点」）
