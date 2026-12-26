import { expect, test } from "bun:test";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { APPS, problems, program, startsOf } from "./apps.ts";

test("the table has an app without a name of its own, one with a dot and one with a digit first", () => {
  const bins = APPS.map((n) => n.bin);
  expect(bins).toContain(undefined);
  for (const sign of [/\./, /^\d/, /-/]) expect(bins.some((bin) => sign.test(bin ?? ""))).toBe(true);
  expect(APPS.every((n) => /^[A-Z_][A-Z0-9_]*$/.test(n.variables))).toBe(true);
  expect(program("ts").match(/@bin/g)?.length).toBe(APPS.length - 1);
});

test("the file of an app is the one that `spec-lang build` says to start", () => {
  const said = "tally.A  40 files written -> out/A\nstart it: out/A/bin/build && out/A/dist/a\ncheck it: out/A/bin/check\n";
  expect(startsOf(`${said}${said.replaceAll("/A", "/B")}`)).toEqual(["out/A/dist/a", "out/B/dist/a"]);
  expect(startsOf("check it: out/A/bin/check\n")).toEqual([]);
});

test("an app that says and writes what it should is not right when it ends with another code", async () => {
  const work = mkdtempSync(join(tmpdir(), "apps-test-"));
  const app = { app: "Tally", rules: "mark", file: "tally", variables: "TALLY" };
  /** One that answers as the printed ones do, and ends so. */
  const ends = (help: number, mark: number) => {
    const dir = mkdtempSync(join(work, "app-"));
    const exe = join(dir, "bin/tally");
    mkdirSync(join(dir, "bin"));
    writeFileSync(
      exe,
      `#!/bin/sh
[ "$1" != --help ] || { echo "usage: tally <command> [args]"; exit ${help}; }
echo '{"rule":"tally.mark"}' >> "$TALLY_LOG"
n=$(wc -l < "$TALLY_LOG" | tr -d ' ')
echo "{\\"version\\":1,\\"marks\\":$n}" > "$TALLY_STORE"
echo "$n"
exit ${mark}
`,
      { mode: 0o755 },
    );
    return problems(app, exe, dir);
  };
  try {
    expect(await ends(0, 0)).toEqual([]);
    expect(await ends(1, 0)).toEqual(["the end of its help: 1, not 0"]);
    expect(await ends(0, 3)).toEqual(Array(2).fill(expect.stringMatching(/^the end of TALLY_STORE=.* mark: 3, not 0$/)));
  } finally {
    rmSync(work, { recursive: true });
  }
});
