import { expect, test } from "bun:test";
import { APPS, program, startsOf } from "./apps.ts";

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
