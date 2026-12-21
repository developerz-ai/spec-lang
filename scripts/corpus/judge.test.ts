import { describe, expect, it } from "bun:test";
import { differences, engineChecks, sideChecks } from "./judge.ts";

const engine = engineChecks(
  [
    '{"stage":"parse","status":"ok"}',
    '{"stage":"test","kind":"case","decl":"a.f","status":"pass"}',
    '{"stage":"test","kind":"case","decl":"a.f","status":"fail"}',
    '{"stage":"test","kind":"law","decl":"a.l","status":"blocked"}',
    "not json",
  ].join("\n"),
);

describe("the corpus judge", () => {
  it("names the rows of a cases table by position", () => {
    expect([...engine]).toEqual([
      ["a.f case[0]", "pass"],
      ["a.f case[1]", "fail"],
      ["a.l", "blocked"],
    ]);
  });

  it("agrees only when every check has the engine's status", () => {
    const same = sideChecks(
      '{"check":"a.f case[0]","status":"pass"}\n{"check":"a.f case[1]","status":"fail"}\n{"check":"a.l","status":"blocked"}',
    );
    expect(differences(engine, same, "rust")).toEqual([]);
  });

  it("reports a wrong status, a missing check and an extra one", () => {
    const other = sideChecks(
      '{"check":"a.f case[0]","status":"fail"}\n{"check":"a.l","status":"blocked"}\n{"check":"a.x","status":"pass"}',
    );
    expect(differences(engine, other, "ts")).toEqual([
      "a.f case[0]: engine pass, ts fail",
      "a.f case[1]: engine fail, ts missing",
      "a.x: engine missing, ts pass",
    ]);
  });

  it("refuses a side that names one check twice", () => {
    expect(() => sideChecks('{"check":"a","status":"pass"}\n{"check":"a","status":"pass"}')).toThrow("a: named twice");
  });
});
