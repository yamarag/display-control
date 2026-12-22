/**
 * リリースのワークフロー（.github/workflows/release-tauri.yml）が使うコマンド。アプリごとの値は、
 * どれも引数で受け取る。
 *
 *   check --cargo-toml <path> [--tag <tag>] [--latest <tag>]
 *     版の番号を出す。タグを渡すと、そのタグで出せるかも確かめる
 *   collect --file <path> --name <name> --version <version> --platforms <a,b>
 *           --base-url <url> --pubkey <key> --out <dir>
 *     署名（<path>.sig）を確かめ、配る名前で <dir> に写す
 *   update-info --version <version> --dir <dir>
 *     collect が置いたものから、latest.json を作る
 */
import { copyFileSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { parseArgs } from "node:util";
import { cargoVersion, platformEntries, releaseProblem, updateInfo, verifySignature } from "./lib";

/** collect が update-info に渡すファイル。配らない */
const PART = ".platforms.json";

const text = { type: "string" } as const;
const { positionals, values } = parseArgs({
  allowPositionals: true,
  options: {
    "cargo-toml": text,
    tag: text,
    latest: text,
    file: text,
    name: text,
    version: text,
    platforms: text,
    "base-url": text,
    pubkey: text,
    out: text,
    dir: text,
  },
});

function need(name: keyof typeof values): string {
  const value = values[name];
  if (!value) throw new Error(`--${name} がありません`);
  return value;
}

const commands: Record<string, () => void> = {
  check() {
    const version = cargoVersion(readFileSync(need("cargo-toml"), "utf8"));
    const problem =
      values.tag && releaseProblem({ tag: values.tag, version, latest: values.latest || null });
    if (problem) throw new Error(problem);
    console.log(version);
  },

  collect() {
    const [source, name, out] = [need("file"), need("name"), need("out")];
    const file = readFileSync(source);
    const signature = readFileSync(`${source}.sig`, "utf8");
    verifySignature({ file, signature, pubkey: need("pubkey"), version: need("version") });

    mkdirSync(out, { recursive: true });
    copyFileSync(source, join(out, name));
    copyFileSync(`${source}.sig`, join(out, `${name}.sig`));
    const url = `${need("base-url")}/${name}`;
    const part = platformEntries(need("platforms").split(","), url, signature);
    writeFileSync(join(out, `${name}${PART}`), JSON.stringify(part));
  },

  "update-info"() {
    const dir = need("dir");
    const parts = readdirSync(dir)
      .filter((name) => name.endsWith(PART))
      .map((name) => join(dir, name));
    const contents = parts.map((path) => JSON.parse(readFileSync(path, "utf8")));
    const info = updateInfo(need("version"), contents);
    writeFileSync(join(dir, "latest.json"), `${JSON.stringify(info, null, 2)}\n`);
    parts.forEach((path) => rmSync(path));
  },
};

try {
  const command = commands[positionals[0] ?? ""];
  if (!command) throw new Error(`コマンドは ${Object.keys(commands).join("、")} のどれかです`);
  command();
} catch (error) {
  console.error(error instanceof Error ? error.message : error);
  process.exit(1);
}
