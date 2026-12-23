import { describe, expect, it } from "bun:test";
import { differences, engineChecks, refusalProblems, sideChecks, stagesInError, unexpected } from "./judge.ts";
import { parseExpected } from "./programs.ts";

const engine = engineChecks(
  [
    '{"stage":"parse","status":"ok"}',
    '{"stage":"test","kind":"case","decl":"a.f","status":"pass","diagnostic":null,"digest":"00000000000000aa"}',
    '{"stage":"test","kind":"case","decl":"a.f","status":"fail","diagnostic":{"severity":"failure","code":"F-CASE"}}',
    '{"stage":"test","kind":"law","decl":"a.l","status":"blocked","diagnostic":{"severity":"blocked","code":"B-FOREIGN"}}',
    "not json",
  ].join("\n"),
);

describe("two sides", () => {
  it("name the rows of a cases table by position", () => {
    expect([...engine]).toEqual([
      ["a.f case[0]", { status: "pass", digest: "00000000000000aa" }],
      ["a.f case[1]", { status: "fail", code: "F-CASE" }],
      ["a.l", { status: "blocked", code: "B-FOREIGN" }],
    ]);
  });

  it("agree when every check has the engine's status and digest", () => {
    const same = sideChecks(
      '{"check":"a.f case[0]","status":"pass","digest":"00000000000000aa"}\n{"check":"a.f case[1]","status":"fail"}\n{"check":"a.l","status":"blocked"}',
    );
    expect(differences(engine, same, "rust")).toEqual([]);
  });

  it("differ on a wrong status, a missing check and an extra one", () => {
    const other = sideChecks(
      '{"check":"a.f case[0]","status":"fail"}\n{"check":"a.l","status":"blocked"}\n{"check":"a.x","status":"pass"}',
    );
    expect(differences(engine, other, "ts")).toEqual([
      "a.f case[0]: engine pass, ts fail",
      "a.f case[1]: engine fail, ts missing",
      "a.x: engine missing, ts pass",
    ]);
  });

  it("differ on another digest, and on none", () => {
    const only = engineChecks('{"stage":"test","kind":"test","decl":"a.t","status":"pass","digest":"00000000000000aa"}');
    const side = (digest: string) => sideChecks(`{"check":"a.t","status":"pass"${digest}}`);
    expect(differences(only, side(""), "ts")).toEqual(["a.t: both pass, on other values: digest 00000000000000aa, ts none"]);
    expect(differences(only, side(',"digest":"00000000000000aa"'), "ts")).toEqual([]);
    expect(differences(only, side(',"digest":"00000000000000ab"'), "ts")).toEqual([
      "a.t: both pass, on other values: digest 00000000000000aa, ts 00000000000000ab",
    ]);
  });

  it("never name one check twice", () => {
    expect(() => sideChecks('{"check":"a","status":"pass"}\n{"check":"a","status":"pass"}')).toThrow("a: named twice");
  });
});

describe("what a program says of itself", () => {
  it("every check is green but those it names, by status and code", () => {
    expect(unexpected(engine, parseExpected("a.f case[1]\tfail\tF-CASE\n"))).toEqual([]);
    expect(unexpected(engine, new Map())).toEqual(["a.f case[1]: expected pass, engine fail F-CASE"]);
    expect(unexpected(engine, parseExpected("a.f case[0]\tfail\tF-CASE\na.f case[1]\tfail\tE-CLAIM\na.gone\tblocked\tF-BLOCKED"))).toEqual([
      "a.f case[0]: expected fail F-CASE, engine pass",
      "a.f case[1]: expected fail E-CLAIM, engine fail F-CASE",
      "a.gone: expected.tsv names no check of the program",
    ]);
  });

  it("a stage before the tests that ends in error is not green, whatever ran after it", () => {
    const linted = '{"stage":"lint","status":"error"}\n{"stage":"lint","severity":"warning","code":"L-UNUSED","message":"x"}';
    expect(stagesInError(linted)).toEqual(["warning[L-UNUSED] x"]);
    expect(stagesInError(linted.replace('"error"', '"warning"'))).toEqual([]);
  });

  it("a side that must refuse gives that one code", () => {
    expect(refusalProblems("E-PLAN-REFUSED", { codes: ["E-PLAN-REFUSED"], why: "" })).toEqual([]);
    expect(refusalProblems("E-PLAN-REFUSED", undefined)).toEqual(["must refuse this program with E-PLAN-REFUSED, and takes it"]);
    expect(refusalProblems("E-PLAN-REFUSED", { codes: ["E-UNSUPPORTED"], why: "no" })).toEqual([
      "must refuse this program with E-PLAN-REFUSED, and refuses it with E-UNSUPPORTED",
      "no",
    ]);
  });
});
