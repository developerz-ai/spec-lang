import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { ROOT } from "../lib/files.ts";
import { MISTAKES, SIDES } from "./mistakes.ts";
import { median, planted, table, watched } from "./run.ts";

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
