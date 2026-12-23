// @vitest-environment node
import { spawnSync } from "node:child_process";
import { chmodSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

const workflow = (name: string) =>
  readFileSync(resolve(__dirname, "../../.github/workflows", name), "utf8");

/** 名前の付いた手順の `run: |` の中身 */
function stepScript(yaml: string, name: string): string {
  const lines = yaml.split("\n");
  const step = lines.indexOf(`      - name: ${name}`);
  const run = lines.indexOf("        run: |", step);
  if (step < 0 || run < 0) throw new Error(`手順「${name}」がありません`);
  const rest = lines.slice(run + 1);
  const end = rest.findIndex((line) => line !== "" && !line.startsWith(" ".repeat(10)));
  return (end < 0 ? rest : rest.slice(0, end)).map((line) => line.slice(10)).join("\n");
}

describe("下書きを出すか、練習だけにするか", () => {
  const expression = workflow("release.yml").match(/^ {6}publish: \$\{\{(.+)\}\}$/m)?.[1];
  const publishes = (event_name: string, ref_type: string) =>
    new Function("github", `return ${expression}`)({ event_name, ref_type });

  it("手で動かせる", () => {
    expect(workflow("release.yml")).toMatch(/^ {2}workflow_dispatch:$/m);
  });

  it.each([
    ["push", "tag", true],
    ["push", "branch", false],
    ["workflow_dispatch", "branch", false],
    ["workflow_dispatch", "tag", false],
  ])("%s（%s）で下書きを出す：%s", (event, ref, expected) => {
    expect(publishes(event, ref)).toBe(expected);
  });
});

describe("下書きを置く手順", () => {
  let dir: string;
  beforeEach(() => {
    dir = mkdtempSync(join(tmpdir(), "draft-"));
  });
  afterEach(() => rmSync(dir, { recursive: true, force: true }));

  /** 作り物の gh で手順を走らせる。`lookup` は、今あるリリースを尋ねられたときの答え */
  function draft(lookup: string) {
    const log = join(dir, "log");
    writeFileSync(
      join(dir, "gh"),
      `#!/bin/bash
case "$*" in
  *DELETE*|"release delete"*|"release create"*) echo "$*" >> "$LOG" ;;
  *) ${lookup} ;;
esac
`,
    );
    chmodSync(join(dir, "gh"), 0o755);
    // GitHub Actions が、shell を書いていない手順を動かすときと同じ形
    const { status, stdout } = spawnSync(
      "bash",
      ["-e", "-c", stepScript(workflow("release-tauri.yml"), "Draft the release")],
      {
        encoding: "utf8",
        env: {
          PATH: `${dir}:${process.env.PATH}`,
          LOG: log,
          GH_REPO: "owner/app",
          GITHUB_REF_NAME: "v0.2.0",
          FILES: dir,
        },
      },
    );
    const calls = existsSync(log) ? readFileSync(log, "utf8").trim().split("\n") : [];
    return { status, stdout, calls };
  }
  const releases = (...list: { id: number; tag_name: string; draft: boolean }[]) =>
    `echo '${JSON.stringify(list)}'`;
  const create = expect.stringMatching(/^release create v0\.2\.0 --draft /);

  it("同じタグのリリースがなければ、下書きを作る", () => {
    const { status, calls } = draft(releases({ id: 1, tag_name: "v0.1.0", draft: false }));
    expect(status).toBe(0);
    expect(calls).toEqual([create]);
  });

  it("同じタグの下書きは、いくつあっても消してから作り直す", () => {
    const { status, calls } = draft(
      releases(
        { id: 3, tag_name: "v0.2.0", draft: true },
        { id: 2, tag_name: "v0.2.0", draft: true },
        { id: 1, tag_name: "v0.1.0", draft: true },
      ),
    );
    expect(status).toBe(0);
    expect(calls).toEqual([
      "api -X DELETE repos/owner/app/releases/3",
      "api -X DELETE repos/owner/app/releases/2",
      create,
    ]);
  });

  it("公開済みなら、何も変えずに失敗する", () => {
    const { status, stdout, calls } = draft(
      releases(
        { id: 2, tag_name: "v0.2.0", draft: true },
        { id: 1, tag_name: "v0.2.0", draft: false },
      ),
    );
    expect(status).not.toBe(0);
    expect(stdout).toContain("::error::v0.2.0 is already published.");
    expect(calls).toEqual([]);
  });

  it("調べるのに失敗したら、「ない」とみなさずに止まる", () => {
    const { status, calls } = draft(`echo "gh: Server Error (HTTP 502)" >&2; exit 1`);
    expect(status).not.toBe(0);
    expect(calls).toEqual([]);
  });
});
