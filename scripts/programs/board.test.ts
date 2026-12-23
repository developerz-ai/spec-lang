import { expect, test } from "bun:test";
import { compare, read, sections } from "./board.ts";

test("a program is named by its heading, and keeps the document's line numbers", () => {
  const doc = "# Tour\n\n## Web: pay for an order\n\n```slg\nfn a() -> Int = 1;\n```\n\n```text\nno\n```\n";
  const [one, ...rest] = sections(doc, "tour.md");
  expect(rest).toEqual([]);
  expect(one?.name).toBe("web");
  expect(one?.source.split("\n").indexOf("fn a() -> Int = 1;")).toBe(5);
});

test("a program with errors says the stage they stop, with its codes counted", () => {
  const error = (code: string, line: number) => ({ severity: "error", code, message: "no `User` in scope", span: { start: { line } } });
  const diagnostics = [error("E-ARITY", 4), error("E-NAME-UNKNOWN", 5), error("E-NAME-UNKNOWN", 6)];
  expect(read(JSON.stringify({ ok: false, result: { stage: "check" }, diagnostics }))).toEqual({
    stage: "check",
    passed: 0,
    checks: 0,
    codes: [
      ["E-NAME-UNKNOWN", 2],
      ["E-ARITY", 1],
    ],
    first: "line 4: no `User` in scope",
  });
});

test("green is every check passed, a warning is no problem, and nothing printed is a crash", () => {
  const checks = [{ check: "a", status: "pass" }, { check: "b" }];
  const diagnostics = [{ severity: "warning", code: "W-LINT-USE", message: "x", span: null }];
  const tested = (passed: number) => read(JSON.stringify({ ok: true, result: { stage: "test", counts: { passed }, checks }, diagnostics }));
  expect(tested(2)).toEqual({ stage: "green", passed: 2, checks: 2, codes: [] });
  expect(tested(1).stage).toBe("test");
  expect(read("").stage).toBe("crashed");
});

test("a program with a check that asked nothing is not green, though every check passed", () => {
  const checks = [{ check: "a", status: "pass" }];
  const message = "no call of `finish` was accepted";
  const diagnostics = [{ severity: "warning", code: "E-VACUOUS", message, span: { start: { line: 50 } } }];
  const reply = { ok: true, result: { stage: "test", counts: { passed: 1 }, checks }, diagnostics };
  expect(read(JSON.stringify(reply))).toEqual({
    stage: "vacuous",
    passed: 1,
    checks: 1,
    codes: [["E-VACUOUS", 1]],
    first: `line 50: ${message}`,
  });
});

test("the list of green programs grows in the order of the documents and says what it lost", () => {
  const all = ["seats", "todo", "web", "cli"];
  expect(compare(["web"], ["seats", "web"], all, all)).toEqual({ lost: [], won: ["seats"], names: ["seats", "web"] });
  expect(compare(["seats", "web"], ["cli"], all, all)).toEqual({ lost: ["seats", "web"], won: ["cli"], names: ["seats", "web", "cli"] });
  // One that did not run is not lost; one that no document has is.
  expect(compare(["seats", "web"], ["web"], all, ["web"]).lost).toEqual([]);
  expect(compare(["old"], [], all, ["web"])).toEqual({ lost: ["old"], won: [], names: ["old"] });
});
