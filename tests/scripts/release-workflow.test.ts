// @vitest-environment node
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";

const workflow = readFileSync(resolve(__dirname, "../../.github/workflows/release.yml"), "utf8");

describe("下書きを出すか、練習だけにするか", () => {
  const expression = workflow.match(/^ {6}publish: \$\{\{(.+)\}\}$/m)?.[1];
  const publishes = (event_name: string, ref_type: string) =>
    new Function("github", `return ${expression}`)({ event_name, ref_type });

  it("手で動かせる", () => {
    expect(workflow).toMatch(/^ {2}workflow_dispatch:$/m);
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
