import { expect, test } from "bun:test";
import { LANGUAGES } from "./faults.ts";
import { edited, missed } from "./run.ts";

test("a fault without its place, or with several, is not planted", () => {
  expect(edited("a b c", { file: "f", from: "b", to: "$&d" })).toBe("a $&d c");
  expect(edited("a b c", { file: "f", from: /b /, to: "" })).toBe("a c");
  for (const from of ["d", /[ab]/]) {
    const plant = () => edited("a b c", { file: "f", from, to: "" });
    expect(plant).toThrow(`its text stands ${from === "d" ? 0 : 2} times in f, not once`);
  }
});

test("a gate that is green, or red without the place, has missed the fault", () => {
  expect(missed({ code: 0, said: "src/a.ts:3" }, "src/a.ts:3")).toBe("the gate is green");
  expect(missed({ code: 1, said: "no such file: bun" }, "src/a.ts:3")).toBe("the gate ends with 1 and does not say `src/a.ts:3`");
  expect(missed({ code: 1, said: "error at src/a.ts:3" }, "src/a.ts:3")).toBeUndefined();
});

test("every language is asked for a wrong rule, a check taken out and an app that ends at once", () => {
  for (const [lang, { faults }] of Object.entries(LANGUAGES)) {
    const names = faults.map((f) => f.name);
    expect(new Set(names).size).toBe(names.length);
    expect([lang, names]).toEqual([lang, expect.arrayContaining(["a rule counts by two", "the app ends at once"])]);
    expect([lang, names.some((n) => /^a (test|law) is taken out$/.test(n))]).toEqual([lang, true]);
    expect([lang, faults.some((f) => f.of === "program")]).toEqual([lang, true]);
  }
});
