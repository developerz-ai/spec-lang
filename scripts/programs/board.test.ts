import { expect, test } from "bun:test";
import { read, sections } from "./board.ts";

test("a program is named by its heading, and keeps the document's line numbers", () => {
  const doc = "# Tour\n\n## Web: pay for an order\n\n```slg\nfn a() -> Int = 1;\n```\n\n```text\nno\n```\n";
  const [one, ...rest] = sections(doc, "tour.md");
  expect(rest).toEqual([]);
  expect(one?.name).toBe("web");
  expect(one?.source.split("\n").indexOf("fn a() -> Int = 1;")).toBe(5);
});

test("a program that fails a stage says which, with its codes counted", () => {
  const error = (code: string, line: number) =>
    JSON.stringify({ stage: "check", severity: "error", code, message: "no `User` in scope", span: { start: { line } } });
  const out = [
    '{"stage":"parse","status":"ok","detail":""}',
    '{"stage":"check","status":"error","detail":"3 errors"}',
    error("E-ARITY", 4),
    error("E-NAME-UNKNOWN", 5),
    error("E-NAME-UNKNOWN", 6),
  ].join("\n");
  expect(read(out)).toEqual({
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

test("green is every check passed, and nothing printed is a crash", () => {
  const summary = (passed: number) => `{"stage":"summary","checks":2,"passed":${passed},"failed":0,"blocked":0}`;
  expect(read(summary(2)).stage).toBe("green");
  expect(read(summary(1)).stage).toBe("test");
  expect(read("").stage).toBe("crashed");
});
