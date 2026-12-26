// What a leg asked is taken from its log, and less than there was is red.
import { afterAll, expect, it } from "bun:test";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { wholeOf } from "./inputs.ts";
import { LEGS } from "./legs.ts";
import { counted, keptOf, numbersOf, readable } from "./numbers.ts";

const root = mkdtempSync(join(tmpdir(), "numbers-"));
afterAll(() => rmSync(root, { recursive: true }));

const said = (n: number, what = "slg blocks") => `$ bin/slg-check docs\nasked: ${n} ${what}\nslg: ${n} blocks, 0 failed\n`;

it("a log says it in the form of asked.ts, and as nextest, bun and spec-lang do", () => {
  expect(numbersOf(`${said(12)}asked: 5 relative links\n${said(3)}`)).toEqual({ "slg blocks": 15, "relative links": 5 });
  expect(numbersOf("     Summary [  35.390s] 232 tests run: 232 passed, 1 skipped\n")).toEqual({ tests: 232 });
  expect(numbersOf("Ran 313 tests across 47 files. [22.74s]\nRan 1 test across 1 file. [2ms]\n")).toEqual({ tests: 314 });
  expect(numbersOf("131 checks: 131 passed, 0 failed, 0 blocked in 1.95s\n1 check: 1 passed, 0 failed, 0 blocked\n")).toEqual({
    checks: 132,
  });
  expect(numbersOf("nobody asked: 3 questions\nall is well\n")).toEqual({});
});

it("a part of a leg knows the number of the whole", () => {
  expect(numbersOf("asked: 249 programs on ts, 13 of them here\n", true)).toEqual({ "programs on ts": 249 });
  expect(numbersOf("  Summary [ 120.917s] 15 tests run: 15 passed (2 slow), 32 skipped\n", true)).toEqual({ tests: 47 });
});

it("a number that is new is red until it is written down, and one that has grown is written anew", () => {
  expect(counted(["docs"], said(100), { root }).wrong).toContain("bin/check --fix docs writes it:\n  100 slg blocks");
  expect(existsSync(join(root, "scripts/gate/asked/docs.txt"))).toBe(false);
  expect(counted(["docs"], said(100), { root, writes: true })).toEqual({ wrote: "scripts/gate/asked/docs.txt" });
  expect(readFileSync(join(root, "scripts/gate/asked/docs.txt"), "utf8")).toEndWith("out.\n100 slg blocks\n");
  for (const n of [90, 100, 111]) expect(counted(["docs"], said(n), { root, writes: true })).toEqual({});
  expect(counted(["docs"], said(112), { root })).toEqual({});
  expect(keptOf("docs", root)).toEqual({ "slg blocks": 100 });
  expect(counted(["docs"], said(112), { root, writes: true })).toEqual({ wrote: "scripts/gate/asked/docs.txt" });
  expect(keptOf("docs", root)).toEqual({ "slg blocks": 112 });
});

it("a number is not written down smaller when another has grown, or a tenth less each time would never be red", () => {
  counted(["two"], `${said(100)}${said(10, "links")}`, { root, writes: true });
  const less = `${said(91)}${said(12, "links")}`;
  expect(counted(["two"], less, { root, writes: true })).toEqual({ wrote: "scripts/gate/asked/two.txt" });
  expect(keptOf("two", root)).toEqual({ "slg blocks": 100, links: 12 });
  expect(counted(["two"], `${said(83)}${said(12, "links")}`, { root, writes: true }).wrong).toContain(
    "asked 83 slg blocks, and there were 100",
  );
});

it("nothing at all is red, whether the log is silent or counts to 0, and nobody writes it down", () => {
  for (const log of ["all is well\n", "0 checks: 0 passed, 0 failed, 0 blocked in 0.1s\n"])
    expect(counted(["none"], log, { root, writes: true }).wrong).toContain("does not say how much it asked");
  expect(existsSync(join(root, "scripts/gate/asked/none.txt"))).toBe(false);
});

it("less than nine tenths is red, also where the tools may write, and so is a leg that says no number any more", () => {
  counted(["few"], `${said(100)}${said(40, "links")}`, { root, writes: true });
  const now = counted(["few"], `${said(89)}${said(40, "links")}`, { root, writes: true });
  expect(now.wrong).toStartWith("asked 89 slg blocks, and there were 100: scripts/gate/asked/few.txt. If that is meant");
  expect(counted(["few"], said(100), { root, writes: true }).wrong).toContain("asked 0 links, and there were 40");
  expect(counted(["few"], "all is well\n", { root }).wrong).toContain("does not say how much it asked");
  expect(keptOf("few", root)).toEqual({ "slg blocks": 100, links: 40 });
});

it("of legs that ran as one the sum is held, of those that have their numbers", () => {
  const ran = (n: number) => `  Summary [ 1.0s] ${n} tests run: ${n} passed, 0 skipped\n`;
  counted(["a"], ran(60), { root, writes: true });
  expect(counted(["a", "b"], ran(60), { root, writes: true })).toEqual({});
  expect(counted(["a", "b"], ran(10), { root }).wrong).toContain("asked 10 tests, and there were 60");
  expect(counted(["a", "b"], "all is well\n", { root }).wrong).toContain("does not say how much it asked");
  counted(["b"], ran(40), { root, writes: true });
  expect(counted(["a", "b"], ran(95), { root, writes: true })).toEqual({});
  expect(counted(["a", "b"], ran(50), { root }).wrong).toContain("asked 50 tests, and there were 100: scripts/gate/asked/a.txt, ");
});

it("every file is of a leg that there is and has a number, which each run asks, for no verdict speaks of them", () => {
  expect(() => readable(LEGS.map(wholeOf))).not.toThrow();
  const at = mkdtempSync(join(root, "files-"));
  const file = (name: string, text: string) => {
    mkdirSync(join(at, "scripts/gate/asked"), { recursive: true });
    writeFileSync(join(at, "scripts/gate/asked", name), text);
  };
  expect(() => readable([], at)).not.toThrow();
  file("a.txt", "# by hand\n12 tests\n");
  expect(() => readable(["a"], at)).not.toThrow();
  expect(() => readable(["b"], at)).toThrow("a.txt: there is no leg a");
  file("a.txt", "many tests\n");
  expect(() => readable(["a"], at)).toThrow("a.txt: `many tests` is not a number and what it counts");
  file("a.txt", "# by hand\n");
  expect(() => readable(["a"], at)).toThrow("a.txt: it has no number");
});
