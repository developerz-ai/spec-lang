import { expect, test } from "bun:test";
import { areLanguages, LANGUAGES, named } from "./faults.ts";
import { edited, missed } from "./run.ts";
import { settled } from "./settled.ts";

test("nothing is cleaned up under a language that still builds, whichever fails first", async () => {
  const ended: string[] = [];
  const builds = async (lang: string, ms: number): Promise<string> => {
    await Bun.sleep(ms);
    ended.push(lang);
    return lang;
  };
  const fails = Promise.reject(new Error("ts: no such file"));
  expect(await settled([fails, builds("rust", 50)]).catch((e: Error) => e.message)).toBe("ts: no such file");
  expect(ended).toEqual(["rust"]);
  expect(await settled([builds("cpp", 20), builds("ruby", 1)])).toEqual(["cpp", "ruby"]);
});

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

test("a language is named once, and is one of the table", () => {
  expect(areLanguages(["ts", "cpp"])).toBe(true);
  for (const wrong of [[], ["ts", "ts"], ["ts", "cobol"], ["toString"]]) expect([wrong, areLanguages(wrong)]).toEqual([wrong, false]);
});

test("words choose the faults that have them in the name", () => {
  expect(named("ruby", "")).toEqual(LANGUAGES.ruby?.faults ?? []);
  expect(named("ruby", "counts by two").map((f) => f.name)).toEqual(["a rule counts by two"]);
  expect(named("ruby", "no such words")).toEqual([]);
});
