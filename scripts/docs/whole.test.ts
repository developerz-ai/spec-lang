import { expect, it } from "bun:test";
import { programs } from "./whole.ts";

it("a program is each fence of spec-lang, with the line it begins on", () => {
  const page = "# x\n\n```slg\na\n\nb\n```\n\n```text\nno\n```\n```slg\nc\n```\n";
  expect(programs(page)).toEqual([
    { line: 3, source: "a\n\nb\n" },
    { line: 12, source: "c\n" },
  ]);
});
