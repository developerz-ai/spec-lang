import { expect, it } from "bun:test";
import { isWell, programs } from "./whole.ts";

it("a program is each fence of spec-lang, with the line it begins on", () => {
  const page = "# x\n\n```slg\na\n\nb\n```\n\n```text\nno\n```\n```slg\nc\n```\n";
  expect(programs(page)).toEqual([
    { line: 3, source: "a\n\nb\n" },
    { line: 12, source: "c\n" },
  ]);
});

it("an app that nobody prints is no fault of a library without a runtime, and of any other it is one", () => {
  const unprinted =
    "lint    error    1 warning\n  warning[E-NOTE-ARG]: an app says which language\nred: 1 warning is denied (--deny warnings): E-NOTE-ARG\n";
  expect(isWell("libs/web/README.md", 1, unprinted)).toBe(true);
  expect(isWell("libs/http/README.md", 1, unprinted)).toBe(false);
  expect(isWell("libs/web/README.md", 1, `${unprinted}  warning[W-LINT-IDLE]: x\n`)).toBe(false);
  expect(isWell("libs/web/README.md", 1, `${unprinted}  error[E-ASSERT]: x\n`)).toBe(false);
  expect(isWell("libs/web/README.md", 1, `${unprinted}  FAIL    law      a_law\n`)).toBe(false);
  expect(isWell("libs/web/README.md", 1, "")).toBe(false);
  expect(isWell("libs/http/README.md", 0, "")).toBe(true);
});
