import { describe, expect, it, spyOn } from "bun:test";
import {
  askedOn,
  compared,
  differences,
  engineChecks,
  errorLines,
  refusalProblems,
  runs,
  sideChecks,
  unexpected,
  warnsOfNothing,
} from "./judge.ts";
import { parseExpected, parseWarns } from "./programs.ts";
import { type Check, type Reply, replyOf, stoppedBy } from "./reply.ts";

/** The engine's answer with these checks, each with the code of what it found. */
const engineSays = (...checks: (Omit<Check, "diagnostic"> & { code?: string })[]) =>
  engineChecks({
    ok: true,
    result: { stage: "test", checks: checks.map(({ code, ...c }, i) => (code ? { ...c, diagnostic: i } : c)) },
    diagnostics: checks.map(({ code = "" }) => ({ severity: "failure", code, message: "" })),
  });

const engine = engineSays(
  { check: "a.f case[0]", status: "pass", digest: "00000000000000aa" },
  { check: "a.f case[1]", status: "fail", code: "F-CASE" },
  { check: "a.l", status: "blocked", code: "B-FOREIGN" },
);

describe("two sides", () => {
  it("are read with the code a check points at", () => {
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
    const only = engineSays({ check: "a.t", status: "pass", digest: "00000000000000aa" });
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

  it("an error or a denied warning is not green, whatever the checks say", () => {
    const warning = { severity: "warning", code: "W-LINT-USE", message: "x" };
    const found = { severity: "failure", code: "F-CASE", message: "y" };
    const checks: Check[] = [{ check: "a.f case[0]", status: "fail", diagnostic: 1 }];
    const linted = (denyWarnings: boolean): Reply => ({
      ok: false,
      result: { stage: "test", settings: { denyWarnings }, checks },
      diagnostics: [warning, found],
    });
    expect(stoppedBy(linted(true))).toEqual([warning]);
    expect(stoppedBy(linted(false))).toEqual([]);
    expect(stoppedBy(linted(true), new Set(["W-LINT-USE"]))).toEqual([]);
    expect(stoppedBy(linted(true), new Set(["W-LINT-OTHER"]))).toEqual([warning]);
    expect(stoppedBy({ ok: false, result: { stage: "check" }, diagnostics: [found] })).toEqual([found]);
  });

  it("a warning carried on purpose is named, and only while it is there", () => {
    expect(parseWarns("# nothing reads what is only there to be evaluated\nW-LINT-UNUSED-LOCAL\n")).toEqual(
      new Set(["W-LINT-UNUSED-LOCAL"]),
    );
    expect(() => parseWarns("unused")).toThrow("warns:");
    expect(() => parseWarns("W-LINT-USE\nW-LINT-USE")).toThrow("once");
    expect(warnsOfNothing(new Set(["W-LINT-USE"]), ["W-LINT-USE"])).toEqual([]);
    expect(warnsOfNothing(new Set(["W-LINT-USE"]), ["F-CASE"])).toEqual([
      "W-LINT-USE: warns names it, and the program does not warn of it",
    ]);
  });

  it("a process that gave no reply has none", () => {
    expect(replyOf("")).toBeUndefined();
    expect(replyOf('{"ok":true,"result":{"sta')).toBeUndefined();
    expect(replyOf('{"ok":true,"result":{"stage":"test"},"diagnostics":[]}\n')?.ok).toBe(true);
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

it("a check that is blocked on both sides is alike, and not compared", () => {
  const checks = (...of: string[]) => sideChecks(of.map((s, i) => `{"check":"c${i}","status":"${s}"}`).join("\n"));
  const engine = checks("pass", "blocked", "fail", "pass");
  expect(runs(engine)).toBe(3);
  expect(compared(engine, engine)).toBe(3);
  expect(compared(engine, checks("pass", "blocked", "blocked"))).toBe(1);
  expect(differences(checks("blocked"), checks("blocked"), "ts")).toEqual([]);
  expect(compared(checks("blocked"), checks("blocked"))).toBe(0);
});

describe("what a compiler said", () => {
  it("begins with its first error", () => {
    const warnings = Array.from({ length: 40 }, (_, i) => `warning: unused variable: \`v${i}\``);
    const rust = ["error[E0308]: mismatched types", "  --> src/m_.rs:4:9", ...warnings];
    expect(errorLines([...warnings, ...rust].join("\n"), 2)).toEqual(rust.slice(0, 2));
    expect(errorLines("a.cpp:3:1: warning: w\na.cpp:9:2: error: e\nnote", 25)).toEqual(["a.cpp:9:2: error: e", "note"]);
    expect(errorLines("m.ts(3,4): error TS2322: no\n", 25)).toEqual(["m.ts(3,4): error TS2322: no"]);
  });

  it("ends with its last words where it names no error", () => {
    expect(errorLines("one\ntwo\nthree\n", 2)).toEqual(["two", "three"]);
  });
});

describe("how much was asked on a side", () => {
  const said = (here: number, elsewhere: number, refused: number): unknown => {
    const log = spyOn(console, "log").mockImplementation(() => undefined);
    try {
      askedOn("cpp", here, elsewhere, refused);
      return log.mock.calls.flat();
    } finally {
      log.mockRestore();
    }
  };

  it("is the checks that were compared, and of a part the number of the whole", () => {
    expect(said(5, 0, 1)).toEqual(["asked: 5 checks compared on cpp"]);
    expect(said(5, 7, 0)).toEqual(["asked: 12 checks compared on cpp, 5 of them here"]);
  });

  it("is something where every program is refused as it says it is, and nothing where none is", () => {
    expect(said(0, 0, 2)).toEqual(["asked: 2 programs refused on cpp"]);
    expect(said(0, 7, 1)).toEqual(["asked: 7 checks compared on cpp, 0 of them here"]);
    for (const elsewhere of [0, 7]) expect(() => said(0, elsewhere, 0)).toThrow("nothing asked: there were no checks compared on cpp");
  });
});
