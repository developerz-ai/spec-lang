import { afterAll, describe, expect, it } from "bun:test";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { refusalProblems } from "./judge.ts";
import { overtaken, takeOut } from "./overtaken.ts";

const root = mkdtempSync(join(tmpdir(), "overtaken-"));
afterAll(() => rmSync(root, { recursive: true }));

const taken = refusalProblems("E-UNSUPPORTED", undefined);
const judged = (name: string, sides: Record<string, string[]>, red: string[] = []) => ({
  program: { name, path: `src/corpus/${name}` },
  red,
  sides: Object.entries(sides).map(([side, problems]) => ({ name: side, problems })),
});

describe("a line of `refused` whose side runs the program", () => {
  it("is overtaken, unless anything else is wrong", () => {
    const [a, b] = [judged("a", { ts: taken, lir: [] }), judged("b", { ts: [], lir: taken })];
    expect(overtaken([a, b]).map((l) => `${l.program} ${l.side}`)).toEqual(["a ts", "b lir"]);
    const other = refusalProblems("E-UNSUPPORTED", { codes: ["E-PLAN-REFUSED"], why: "" });
    for (const wrong of [
      judged("c", { ts: other }),
      judged("c", { ts: ["a.f: pass, engine fail"] }),
      judged("c", {}, ["a.f: expected pass"]),
    ])
      expect(overtaken([a, wrong])).toEqual([]);
    expect(overtaken([judged("c", { ts: [] })])).toEqual([]);
  });

  it("goes, and the file with its last one", async () => {
    const path = "src/corpus/a";
    const file = join(root, path, "refused");
    mkdirSync(join(root, path), { recursive: true });
    writeFileSync(file, "# why\nts E-UNSUPPORTED\nrust E-UNSUPPORTED\n");
    await takeOut([{ program: "a", path, side: "ts" }], root);
    expect(readFileSync(file, "utf8")).toBe("# why\nrust E-UNSUPPORTED\n");
    await takeOut([{ program: "a", path, side: "rust" }], root);
    expect(existsSync(file)).toBe(false);
  });
});
