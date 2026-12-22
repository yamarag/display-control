import { createHash, createPublicKey, verify } from "node:crypto";

/** 更新情報の `platforms`。鍵は `darwin-aarch64` のような「OS-CPU」 */
export type Platforms = Record<string, { url: string; signature: string }>;

const VERSION = /^\d+\.\d+\.\d+$/;

/** `[package]` の `version`。ほかの節にも同じ名前の項目がある */
export function cargoVersion(cargoToml: string): string {
  const section = cargoToml.split(/^(?=\[)/m).find((part) => /^\[package\]/.test(part));
  const version = section?.match(/^version\s*=\s*"([^"]+)"/m)?.[1];
  if (!version) throw new Error("Cargo.toml の [package] に version がありません");
  return version;
}

/** このタグで出せない理由。出せるなら null。`latest` は公開済みの最新のタグ */
export function releaseProblem({
  tag,
  version,
  latest,
}: {
  tag: string;
  version: string;
  latest: string | null;
}): string | null {
  if (!VERSION.test(version)) return `番号 ${version} が「数字.数字.数字」の形ではありません`;
  if (tag !== `v${version}`)
    return `タグ ${tag} が、Cargo.toml の番号のタグ v${version} と違います`;
  if (latest && !isNewer(version, latest.replace(/^v/, "")))
    return `${tag} は、公開済みの ${latest} より新しくありません`;
  return null;
}

function isNewer(version: string, than: string) {
  const [a, b] = [version, than].map((text) => text.split(".").map(Number));
  const index = a.findIndex((part, i) => part !== b[i]);
  return index >= 0 && a[index] > b[index];
}

/** アプリと同じく、base64 でない文字が混ざっていれば受け付けない（Node はそのままだと読み飛ばす） */
function decode(text: string): Buffer {
  const bytes = Buffer.from(text, "base64");
  if (bytes.toString("base64") !== text)
    throw new Error("公開鍵か署名に、余計な文字が混ざっています");
  return bytes;
}

/** Ed25519 の公開鍵そのもの（32バイト）を、Node が読める形にするための前置き */
const SPKI_PREFIX = Buffer.from("302a300506032b6570032100", "hex");

/**
 * アプリが更新を入れる前にするのと同じ確かめを、配る前にする。だめなら失敗する。
 * 形は minisign：2行目が「種類2・鍵の番号8・署名64」、4行目が、その署名とコメントへの署名。
 */
export function verifySignature({
  file,
  signature,
  pubkey,
  version,
}: {
  file: Buffer;
  signature: string;
  pubkey: string;
  version: string;
}): void {
  const key = decode(decode(pubkey).toString().split("\n")[1] ?? "");
  if (key.length !== 42) throw new Error("公開鍵の形が正しくありません");
  const [, body = "", commentLine = "", global = ""] = decode(signature).toString().split("\n");
  const signed = decode(body);
  if (signed.length !== 74 || signed.subarray(0, 2).toString() !== "ED")
    throw new Error("署名の形が正しくありません");
  if (!signed.subarray(2, 10).equals(key.subarray(2, 10)))
    throw new Error("署名した鍵が、アプリに入れる公開鍵と違います");

  const publicKey = createPublicKey({
    key: Buffer.concat([SPKI_PREFIX, key.subarray(10)]),
    format: "der",
    type: "spki",
  });
  const fileSignature = signed.subarray(10);
  const hash = createHash("blake2b512").update(file).digest();
  if (!verify(null, hash, publicKey, fileSignature)) throw new Error("署名がファイルと合いません");

  const comment = commentLine.replace(/^trusted comment: /, "");
  const commented = Buffer.concat([fileSignature, Buffer.from(comment)]);
  if (!verify(null, commented, publicKey, decode(global)))
    throw new Error("署名のコメントが書き換えられています");
  if (!comment.split("\t").includes(`version:${version}`))
    throw new Error(`署名の中の版が ${version} ではありません（${comment}）`);
}

export function platformEntries(platforms: string[], url: string, signature: string): Platforms {
  return Object.fromEntries(platforms.map((platform) => [platform, { url, signature }]));
}

/** Tauri の更新機能が読む `latest.json` の中身 */
export function updateInfo(version: string, parts: Platforms[]) {
  const platforms: Platforms = {};
  for (const [platform, entry] of parts.flatMap((part) => Object.entries(part))) {
    if (platform in platforms) throw new Error(`${platform} のファイルが2つあります`);
    platforms[platform] = entry;
  }
  if (Object.keys(platforms).length === 0) throw new Error("配るファイルがありません");
  return { version, platforms };
}
