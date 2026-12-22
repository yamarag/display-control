// @vitest-environment node
import { spawnSync } from "node:child_process";
import { createHash, generateKeyPairSync, type KeyObject, sign } from "node:crypto";
import { mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import {
  cargoVersion,
  platformEntries,
  releaseProblem,
  updateInfo,
  verifySignature,
} from "../../scripts/release/lib";

const base64 = (text: string) => Buffer.from(text).toString("base64");

/** Tauri の CLI と同じ形（minisign）の、テストの間だけの鍵 */
function makeKey(id = "12345678") {
  const { publicKey, privateKey } = generateKeyPairSync("ed25519");
  const raw = publicKey.export({ format: "der", type: "spki" }).subarray(-32);
  const body = Buffer.concat([Buffer.from("Ed"), Buffer.from(id), raw]).toString("base64");
  return { id, privateKey, pubkey: base64(`untrusted comment: minisign public key\n${body}\n`) };
}

function signFile(
  file: Buffer,
  { id, privateKey }: { id: string; privateKey: KeyObject },
  comment = "timestamp:1700000000\tfile:app.tar.gz\tversion:0.2.0",
) {
  const signature = sign(null, createHash("blake2b512").update(file).digest(), privateKey);
  const body = Buffer.concat([Buffer.from("ED"), Buffer.from(id), signature]).toString("base64");
  const global = sign(null, Buffer.concat([signature, Buffer.from(comment)]), privateKey);
  return base64(
    `untrusted comment: signature\n${body}\ntrusted comment: ${comment}\n${global.toString("base64")}\n`,
  );
}

describe("版の番号", () => {
  it("[package] の番号を読み、依存の番号と間違えない", () => {
    const toml = `[dependencies]\nserde = { version = "1.0.0" }\n[dependencies.tauri]\nversion = "2.0.0"\n\n[package]\nname = "app"\nversion = "0.2.0"\nrust-version = "1.92"\n`;
    expect(cargoVersion(toml)).toBe("0.2.0");
  });

  it("[package] に番号がなければ失敗する", () => {
    expect(() => cargoVersion(`[package]\nname = "app"\n[a]\nversion = "1.0.0"\n`)).toThrow();
  });

  it.each([
    ["v0.1.0", "0.1.0", null],
    ["v0.2.0", "0.2.0", "v0.1.9"],
    ["v0.10.0", "0.10.0", "v0.9.0"],
    ["v1.0.0", "1.0.0", "v0.99.99"],
  ])("%s は出せる（番号 %s、公開済み %s）", (tag, version, latest) => {
    expect(releaseProblem({ tag, version, latest })).toBeNull();
  });

  it.each([
    ["v0.2.0", "0.1.0", null, "Cargo.toml"],
    ["0.1.0", "0.1.0", null, "v0.1.0"],
    ["v1.0", "1.0", null, "数字.数字.数字"],
    ["v1.0.0-beta", "1.0.0-beta", null, "数字.数字.数字"],
    ["v0.1.0", "0.1.0", "v0.1.0", "新しくありません"],
    ["v0.9.0", "0.9.0", "v0.10.0", "新しくありません"],
  ])("%s は出せない（番号 %s、公開済み %s）", (tag, version, latest, reason) => {
    expect(releaseProblem({ tag, version, latest })).toContain(reason);
  });
});

describe("署名", () => {
  const file = Buffer.from("the app");
  const key = makeKey();
  const good = { file, signature: signFile(file, key), pubkey: key.pubkey, version: "0.2.0" };

  it("正しい署名を通す", () => {
    expect(() => verifySignature(good)).not.toThrow();
  });

  it.each([
    ["ファイルが違う", { file: Buffer.from("another app") }],
    ["鍵の番号が違う", { pubkey: makeKey("87654321").pubkey }],
    ["番号が同じで中身の違う鍵", { pubkey: makeKey().pubkey }],
    ["公開鍵が空", { pubkey: "" }],
    // アプリは受け付けないので、このまま配ると、入れた人に更新を届けられなくなる
    ["公開鍵の後ろに余計な文字がある", { pubkey: `${key.pubkey}\r` }],
    ["公開鍵の途中に空白がある", { pubkey: `${key.pubkey.slice(0, 20)} ${key.pubkey.slice(20)}` }],
    ["署名の後ろに余計な文字がある", { signature: `${good.signature}\n` }],
    ["別の版の署名", { version: "0.3.0" }],
    ["版のない署名", { signature: signFile(file, key, "timestamp:1700000000") }],
    ["署名が空", { signature: "" }],
  ])("%s なら失敗する", (_, changed) => {
    expect(() => verifySignature({ ...good, ...changed })).toThrow();
  });

  it("後から書き換えた版の番号を信じない", () => {
    const text = Buffer.from(good.signature, "base64").toString();
    const signature = base64(text.replace("version:0.2.0", "version:0.3.0"));
    expect(() => verifySignature({ ...good, signature, version: "0.3.0" })).toThrow();
  });
});

describe("更新情報", () => {
  const mac = platformEntries(["darwin-x86_64", "darwin-aarch64"], "https://x/mac", "m");
  const windows = platformEntries(["windows-x86_64"], "https://x/win", "w");

  it("OS ごとの情報を1つにまとめる", () => {
    expect(updateInfo("0.2.0", [mac, windows])).toEqual({
      version: "0.2.0",
      platforms: {
        "darwin-x86_64": { url: "https://x/mac", signature: "m" },
        "darwin-aarch64": { url: "https://x/mac", signature: "m" },
        "windows-x86_64": { url: "https://x/win", signature: "w" },
      },
    });
  });

  it("同じ OS が重なるか、1つもなければ失敗する", () => {
    expect(() => updateInfo("0.2.0", [mac, mac])).toThrow("darwin-x86_64");
    expect(() => updateInfo("0.2.0", [])).toThrow();
  });
});

describe("コマンド", () => {
  const script = resolve(import.meta.dirname, "../../scripts/release/release.ts");
  let dir: string;
  const run = (...args: string[]) => spawnSync("bun", [script, ...args], { encoding: "utf8" });

  beforeEach(() => {
    dir = mkdtempSync(join(tmpdir(), "release-"));
    writeFileSync(join(dir, "Cargo.toml"), `[package]\nversion = "0.2.0"\n`);
  });
  afterEach(() => rmSync(dir, { recursive: true, force: true }));

  it("check は、出せるときだけ番号を出す", () => {
    const check = (...args: string[]) =>
      run("check", "--cargo-toml", join(dir, "Cargo.toml"), ...args);
    expect(check()).toMatchObject({ status: 0, stdout: "0.2.0\n" });
    // 公開した版がまだないとき、CI は空の文字を渡す
    expect(check("--tag", "v0.2.0", "--latest", "")).toMatchObject({
      status: 0,
      stdout: "0.2.0\n",
    });
    const wrong = check("--tag", "v0.3.0");
    expect(wrong).toMatchObject({ status: 1, stdout: "" });
    expect(wrong.stderr).toContain("Cargo.toml");
  });

  it("collect と update-info で、配るファイルと latest.json がそろう", () => {
    const key = makeKey();
    const file = join(dir, "アプリ.app.tar.gz");
    writeFileSync(file, "the app");
    writeFileSync(`${file}.sig`, signFile(Buffer.from("the app"), key));
    const out = join(dir, "out");
    const name = "app_0.2.0_universal.app.tar.gz";
    const collect = (pubkey: string) =>
      run(
        ...["collect", "--file", file, "--name", name, "--version", "0.2.0"],
        ...["--platforms", "darwin-x86_64,darwin-aarch64", "--base-url", "https://x/v0.2.0"],
        ...["--pubkey", pubkey, "--out", out],
      );
    expect(collect(makeKey().pubkey).status).toBe(1);

    expect(collect(key.pubkey)).toMatchObject({ status: 0, stderr: "" });
    expect(run("update-info", "--version", "0.2.0", "--dir", out)).toMatchObject({ status: 0 });
    expect(readdirSync(out).sort()).toEqual([name, `${name}.sig`, "latest.json"].sort());
    expect(readFileSync(join(out, name), "utf8")).toBe("the app");
    const entry = {
      url: `https://x/v0.2.0/${name}`,
      signature: readFileSync(`${file}.sig`, "utf8"),
    };
    expect(JSON.parse(readFileSync(join(out, "latest.json"), "utf8"))).toEqual({
      version: "0.2.0",
      platforms: { "darwin-x86_64": entry, "darwin-aarch64": entry },
    });
  });
});
