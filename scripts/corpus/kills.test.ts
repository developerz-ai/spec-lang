import { describe, expect, it } from "bun:test";
import { drawn, heard, parseKills } from "./kills.ts";

describe("kills.txt", () => {
  it("has calls and questions, each as a shell and as a test says it", () => {
    expect(parseKills('# what\nrounds 9\ndue ^1: \ncall ["add","a b"] add("a b")\nask ["list"] list()\n')).toEqual({
      rounds: 9,
      due: /^1: /,
      calls: [{ args: ["add", "a b"], says: 'add("a b")' }],
      asks: [{ args: ["list"], says: "list()" }],
    });
    for (const line of ["call add add()", 'say ["a"] a()', 'call ["a"]', "rounds many", "due"])
      expect(() => parseKills(`${line}\n`)).toThrow("kills.txt:1");
    expect(() => parseKills('rounds 9\ncall ["a"] a()\n')).toThrow("an `ask`");
  });
});

describe("what waited", () => {
  const fell = ["1: tea", "2: eggs", "3: bread"];
  it("is said in order, each line at least once", () => {
    expect(heard(fell, fell, 0)).toBeUndefined();
    expect(heard(["1: tea", "3: bread"], fell, 9)).toBe('"3: bread" comes before "2: eggs"');
    expect(heard(["1: tea", "2: eggs"], fell, 9)).toBe('"3: bread" is not said');
    expect(heard([], [], 0)).toBeUndefined();
  });
  it("is said again only after a kill, from where it began", () => {
    const twice = ["1: tea", "2: eggs", "1: tea", "2: eggs", "3: bread"];
    expect(heard(twice, fell, 1)).toBeUndefined();
    expect(heard(twice, fell, 0)).toBe("lines are said again 1 times after 0 kills");
    expect(heard(["2: eggs", ...fell], fell, 1)).toBe('"2: eggs" comes before "1: tea"');
  });
});

it("a seed decides what is drawn", () => {
  const of = (seed: number) => Array.from({ length: 200 }, drawn(seed).bind(undefined, 10));
  expect(of(1)).toEqual(of(1));
  expect(of(1)).not.toEqual(of(2));
  expect(new Set(of(3)).size).toBe(10);
});
