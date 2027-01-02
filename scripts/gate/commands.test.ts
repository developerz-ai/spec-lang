import { afterAll, describe, expect, it } from "bun:test";
import { chmodSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { ROOT } from "../lib/files.ts";

const dir = mkdtempSync(join(tmpdir(), "commands-"));
afterAll(() => rmSync(dir, { recursive: true }));

describe("bin/test", () => {
  for (const tool of ["cargo", "cargo-nextest", "cc"]) {
    writeFileSync(join(dir, tool), '#!/bin/sh\nprintf "%s\\n" "$@"\n');
    chmodSync(join(dir, tool), 0o755);
  }
  const asked = (...args: string[]) => {
    const env = { ...process.env, PATH: `${dir}:${process.env.PATH}` };
    return Bun.spawnSync([join(ROOT, "bin/test"), ...args], { env })
      .stdout.toString()
      .trim()
      .split("\n")
      .slice(2);
  };

  it("takes the name of a file of tests, which nextest would look for in the names of tests alone", () => {
    expect(asked("cli", "golden")).toEqual(["-p", "spec-lang-cli", "-E", "binary(=golden) + test(golden)"]);
    expect(asked("cli", "golden", "every_case", "--no-capture").slice(4)).toEqual(["every_case", "--no-capture"]);
  });

  it("hands on every other word as it stands", () => {
    expect(asked("engine", "timer", "--no-capture")).toEqual(["-p", "spec-lang-engine", "timer", "--no-capture"]);
    expect(asked("cli")).toEqual(["-p", "spec-lang-cli"]);
    expect(asked()).toEqual(["--workspace"]);
  });
});

describe("bin/slg-check", () => {
  it("says the line of the file, what stood there, and what was forgotten", () => {
    const body = "fn a() -> Int = {\n  let x = 1\n  return x;\n}\n";
    const texts = {
      "a.slg": body,
      "a.md": `# A\n\n\`\`\`slg\n${body}\`\`\`\n`,
      "b.slg": "fn a() -> Int = {\n  let x = 1;\n",
    };
    for (const [name, text] of Object.entries(texts)) writeFileSync(join(dir, name), text);
    const paths = Object.keys(texts).map((name) => join(dir, name));
    const { stderr } = Bun.spawnSync([join(ROOT, "bin/slg-check"), ...paths]);
    const said = stderr.toString().replaceAll(`${dir}/`, "").trim().split("\n");
    expect(said.map((line) => line.replace(/, or \d+ others$/, ""))).toEqual([
      "a.slg:3:3: does not parse: found `return`, expected `;`",
      "a.md:6:3: does not parse: found `return`, expected `;`",
      "b.slg:2:13: does not parse: found the end, expected `}`",
    ]);
  });
});
