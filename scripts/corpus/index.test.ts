import { describe, expect, it } from "bun:test";
import { countOf, type Entry, entriesOf, indexed, pinned } from "./index.ts";
import type { Checks } from "./judge.ts";
import type { Program } from "./programs.ts";

const table = (...rows: string[]): string =>
  ["# Corpus", "", "| Program | Checks | Pins |", "|---|---|---|", ...rows, "", "End."].join("\n");
const [a, b, p] = ["| `app-a` | 2 | an app |", "| `f01-b` | 6 (5 fail) | a form |", "| [`p01-c`](p01-c/README.md) | 10 | a design |"];
const entry = (name: string, count: string): Entry => ({ name, count, pins: () => "what it says" });

describe("the index of the corpus", () => {
  it("is right when each program that was judged has its count, and says nothing of the others", () => {
    const text = table(a, b, p);
    expect(indexed(text, [entry("app-a", "2"), entry("p01-c", "10")])).toEqual({ text, wrong: [] });
  });

  it("is told a count that is off, and gets it", () => {
    const { text, wrong } = indexed(table(a, b, p), [entry("f01-b", "7 (5 fail)"), entry("p01-c", "11")]);
    expect(wrong).toEqual([
      { name: "f01-b", says: "6 (5 fail) in its row, and it has 7 (5 fail)" },
      { name: "p01-c", says: "10 in its row, and it has 11" },
    ]);
    expect(text).toBe(table(a, b.replace("6 (", "7 ("), p.replace("| 10 |", "| 11 |")));
  });

  it("gets a row for a program that has none, behind the last of its kind, or of all but the designs", () => {
    const { text, wrong } = indexed(table(a, b, p), [entry("app-z", "3"), entry("world-x", "1 (1 fails)")]);
    expect(wrong).toEqual([
      { name: "app-z", says: "no row" },
      { name: "world-x", says: "no row" },
    ]);
    expect(text).toBe(table(a, "| `app-z` | 3 | what it says |", b, "| `world-x` | 1 (1 fails) | what it says |", p));
  });
});

it("has no row of a program that the engine does not take as it says: one with an error has run no check", () => {
  const judged = (name: string, red: string[], engine?: Checks) => ({
    program: { name, path: `src/corpus/${name}` } as Program,
    red,
    engine,
  });
  const two: Checks = new Map(["a", "b"].map((check) => [check, { status: "pass" }]));
  const all = [judged("app-a", [], two), judged("f01-b", ["error[E-PARSE] no"], new Map()), judged("p01-c", ["not judged"])];
  expect(entriesOf(all).map(({ name, count }) => [name, count])).toEqual([["app-a", "2"]]);
  expect(entriesOf([{ ...judged("sheet", [], two), program: { name: "sheet", path: "pocs/sheet" } as Program }])).toEqual([]);
});

it("counts what is not green by its kind", () => {
  const checks = (...of: string[]) => new Map(of.map((status, i) => [String(i), { status }])) as unknown as Checks;
  expect([countOf(checks("pass", "pass")), countOf(checks("pass", "fail")), countOf(checks("fail", "fail", "blocked"))]).toEqual([
    "2",
    "2 (1 fails)",
    "3 (2 fail, 1 blocked)",
  ]);
});

it("takes the first sentence that a program says of itself", () => {
  expect(pinned("// A default is worked\n// out first. In a rule, too.\nstate a: Int = 0;\n", "x")).toBe("A default is worked out first");
  expect(pinned("// app-x pins: a | b.\n", "app-x")).toBe("a \\| b");
  expect(pinned("state a: Int = 0;\n", "x")).toBe("TODO: what it pins");
});
