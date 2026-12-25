import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { ROOT } from "../lib/files.ts";
import { MISTAKES, SIDES } from "./mistakes.ts";
import { mistakesOf, TABLED, tables, under, withMistake } from "./programs.ts";
import { planted, table } from "./run.ts";
import { median, SAYS, watched } from "./watched.ts";

const FROM = { "spec-lang": "src", bun: "out/bun", ruby: "out/ruby", rust: "out/rust", cpp: "out/cpp" };

test("every mistake can be planted in every project", () => {
  for (const { edits } of MISTAKES) {
    for (const side of SIDES) {
      const text = readFileSync(join(ROOT, "pocs/todo-app", FROM[side], edits[side].file), "utf8");
      expect(planted(text, edits[side])).toContain(edits[side].becomes);
    }
  }
});

test("a mistake is planted in the one place it is meant for", () => {
  const edit = { file: "a", is: "x = 1", becomes: "x = $&" };
  expect(planted("x = 1;", edit)).toBe("x = $&;");
  expect(() => planted("x = 1; x = 1;", edit)).toThrow("not there exactly once");
  expect(() => planted("y", edit)).toThrow("not there exactly once");
});

test("the first line that says what is wrong counts, and no step runs after one that failed", async () => {
  const sh = (script: string) => ["sh", "-c", script];
  const found = await watched(
    [sh("echo fine"), sh("echo error: a; sleep 0.2; echo error: b; exit 3"), sh("echo error: c")],
    ROOT,
    /^error/,
  );
  expect(found).toMatchObject({ line: "error: a", code: 3 });
  expect(found.end - (found.first ?? 0)).toBeGreaterThan(0.15);
  expect(await watched([sh("echo fine")], ROOT, /^error/)).toMatchObject({ code: 0 });
  expect((await watched([sh("printf 'error: no line feed'")], ROOT, /^error/)).line).toBe("error: no line feed");
});

test("the table says where a side missed a mistake", () => {
  const row = { mistake: "syntax", side: "bun" as const, first: Number.POSITIVE_INFINITY, end: 1, cpu: 1, line: "" };
  expect(table([row], ["bun"]).split("\n")[2]).toBe("| syntax: an operand is missing | missed (1.000) |");
  expect(median([3, 1, 2])).toBe(2);
});

test("every mistake of the larger programs can be planted, and there are as many as the pages say", () => {
  const all = TABLED.flatMap((poc) => mistakesOf(poc).map((mistake) => ({ poc, mistake })));
  for (const { poc, mistake } of all) {
    const text = readFileSync(join(ROOT, "pocs", poc, "src", mistake.file), "utf8");
    expect(withMistake(text, mistake)).not.toBe(text);
  }
  const said = [...readFileSync(join(ROOT, "scripts/loop/README.md"), "utf8").matchAll(/\b(\d+) mistakes\b/g)].map((m) => Number(m[1]));
  expect(new Set(said)).toEqual(new Set([all.length]));
});

test("a mistake whose text is gone is no mistake that was missed", () => {
  const mistake = {
    name: "m",
    file: "a.slg",
    edits: [
      ["x", "$&y"],
      ["z", ""],
    ] as [string, string][],
  };
  expect(withMistake("x x z", mistake)).toBe("$&y x ");
  expect(() => withMistake("x", mistake)).toThrow("m: a.slg has no such text: z");
});

test("the early word counts as said, a passed check does not", () => {
  expect(["error[E-TYPE]: a", "    FAIL    law", "  red: m.law on trace 1 of 200"].every((line) => SAYS.test(line))).toBe(true);
  expect(["    pass    law  FAIL", "test    failure  seed 0"].some((line) => SAYS.test(line))).toBe(false);
});

test("the tables have the middle, one in ten above it and the longest", () => {
  const ten = [10, 1, 9, 2, 8, 3, 7, 4, 6, 5];
  expect([median(ten), under(ten, 0.9), under([], 0.9)]).toEqual([6, 10, Number.NaN]);
  const red = { program: "chess", mistake: "a", first: 0.1, end: 1, fast: Number.POSITIVE_INFINITY };
  const said = tables({ mistakes: [red], words: [{ program: "chess", word: "that nothing has", end: 0.012 }] });
  expect(said.split("\n")[2]).toBe("| chess | 1 | 0.100, 0.100, 0.100 | 1.000, 1.000, 1.000 | missed, missed, missed |");
  expect(said.split("\n").at(-1)).toBe("| chess | 0.012 |");
});
