import { expect, test } from "bun:test";
import { read, sections } from "./board.ts";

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
