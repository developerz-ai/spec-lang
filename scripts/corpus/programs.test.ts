import { describe, expect, it } from "bun:test";
import { parseExpected, parseRefused, programs } from "./programs.ts";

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
    for (const text of ["go E-X", "ts", "ts E-X\nts E-X", "ts E-X because"]) expect(() => parseRefused(text, ["ts"])).toThrow("refused");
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
});
