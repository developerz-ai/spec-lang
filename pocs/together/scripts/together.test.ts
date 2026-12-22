import { expect, test } from "bun:test";
import { mangled } from "./company.ts";
import { build } from "./page.ts";
import { ROOT, toolchain } from "./slg.ts";
import { story } from "./vectors.ts";

function run(command: string[], cwd: string): string {
  const { stdout, stderr, exitCode } = Bun.spawnSync(command, { cwd });
  return exitCode === 0 ? "" : `${stdout}${stderr}`;
}

test("the five published algorithms do in rivals/ what is published of them", () => {
  expect(run([toolchain(), "test", "rivals", "--deny", "warnings"], ROOT)).toBe("");
}, 60_000);

test("the page lints like the scripts and is one file", async () => {
  expect(run(["bunx", "biome", "check", "../web"], import.meta.dir)).toBe("");
  const page = await build();
  expect(page).not.toContain("/*SCRIPT*/");
  expect(page).not.toMatch(/(src|href)=/);
}, 60_000);

test("the network loses nothing, and brings some of it twice and out of order", () => {
  const lines = Array.from({ length: 20 }, (_, i) => `${i}`);
  let seed = 7;
  const roll = (below: number) => {
    seed = (seed * 16807) % 2147483647;
    return seed % below;
  };
  const out = mangled(lines, roll);
  expect([...new Set(out)].sort()).toEqual([...lines].sort());
  expect(out.length).toBeGreaterThan(20);
  expect([...new Set(out)]).not.toEqual(lines);
});

test("a history becomes a story: a desk for each transaction, numbered as ties are broken", () => {
  const txns = [
    { span: [0, 2] as [number, number], parents: [], agent: "b", seqStart: 0, ops: [[0, 0, "hi"]] as [number, number, string][] },
    { span: [2, 3] as [number, number], parents: [1], agent: "a", seqStart: 0, ops: [[0, 1, ""]] as [number, number, string][] },
    { span: [3, 4] as [number, number], parents: [1], agent: "b", seqStart: 2, ops: [[2, 0, "!"]] as [number, number, string][] },
  ];
  expect(story({ txns, endContent: "i!" }).split("\n")).toEqual([
    "2 edits 0 0 hi",
    "1 hears 2",
    "1 edits 0 1 ",
    "3 hears 2",
    "3 edits 2 0 !",
    "4 hears 1 3",
    "4 reads",
  ]);
});
