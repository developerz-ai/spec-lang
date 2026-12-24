import { describe, expect, it } from "bun:test";
import { type Program, parseExpected, parseRefused, part, programs } from "./programs.ts";

describe("expected.tsv", () => {
  it("names a check, how it ends and why", () => {
    const text = "# the law with the hole\n\na.l\tblocked\tF-BLOCKED\na.f case[1]\tfail\tF-CASE\n";
    expect([...parseExpected(text)]).toEqual([
      ["a.l", { status: "blocked", code: "F-BLOCKED" }],
      ["a.f case[1]", { status: "fail", code: "F-CASE" }],
    ]);
  });

  it("refuses a line that says less, or says that a check passes", () => {
    for (const line of ["a.l", "a.l\tfail", "a.l\tpass\tF-CASE", "a.l fail F-CASE", "a.l\tfail\tF-LAW\nx\tfail\tF-LAW\nx\tfail\tF-LAW"])
      expect(() => parseExpected(line)).toThrow("expected.tsv");
  });
});

describe("refused", () => {
  it("names each side once, with its code", () => {
    expect([...parseRefused("ts  E-PLAN-REFUSED\nruby E-PLAN-REFUSED\n", ["ts", "ruby"])]).toEqual([
      ["ts", "E-PLAN-REFUSED"],
      ["ruby", "E-PLAN-REFUSED"],
    ]);
    for (const text of ["go E-X", "ts", "ts E-X\nts E-X", "ts E-X because", "# why\n", ""])
      expect(() => parseRefused(text, ["ts"])).toThrow("refused");
  });
});

describe("the programs", () => {
  it("are the corpus, the suites of the libraries and every POC, by name", () => {
    const names = programs(["lir", "rust", "ts", "ruby", "cpp"]).map((p) => p.name);
    expect(names).toContain("f01-records");
    expect(names).toContain("libs-text");
    expect(names).toContain("todo-app");
    expect(names).toEqual([...names].sort());
  });

  it("are split in parts that hold each of them once and are about as large as each other", () => {
    const all = programs(["lir", "rust", "ts", "ruby", "cpp"]);
    const three = [1, 2, 3].map((i) => part(all, i, 3).map((p) => p.name));
    expect(three.flat().sort()).toEqual(all.map((p) => p.name).sort());
    for (const names of three) expect(names.length).toBeGreaterThan(all.length / 6);
    expect(part(all, 1, 1)).toEqual(all);
  });

  it("stay in their part when another one comes: its earlier answers are kept there", () => {
    const all = programs(["lir", "rust", "ts", "ruby", "cpp"]);
    const partOf = (of: Program[]) => new Map([1, 2, 3, 4, 5, 6].flatMap((i) => part(of, i, 6).map((p) => [p.name, i])));
    const before = partOf(all);
    const [some] = all as [Program];
    const news = ["a-new-one", "m-new-one", "z-new-one"].map((name) => partOf([...all, { ...some, name }]));
    const moved = news.map((after) => [...before].filter(([name, i]) => after.get(name) !== i).length);
    expect(Math.max(...moved)).toBeLessThan(all.length / 10);
  });
});
