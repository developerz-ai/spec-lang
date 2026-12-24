import { expect, test } from "bun:test";
import { counted, judged } from "./run.ts";

test("the count is read from what cachegrind says", () => {
  expect(counted("==12== \n==12== I refs:        1,234,567,890\n")).toBe(1_234_567_890);
  expect(counted("valgrind: no such file")).toBeUndefined();
});

test("above its budget and far below it a program does not hold, near it it does, and each is told", () => {
  const budget = { chess: 100, sheet: 100, todo: 100 };
  expect(judged(budget, { chess: 110, sheet: 80 })).toEqual([
    { line: "chess: 110 M instructions, 110 % of its budget of 100 M", holds: true },
    { line: "sheet: 80 M instructions, 80 % of its budget of 100 M", holds: true },
  ]);
  expect(judged(budget, { chess: 111, sheet: 79, other: 5 })).toEqual([
    { line: "chess: 111 M instructions, 111 % of its budget of 100 M: it costs more", holds: false },
    { line: "sheet: 79 M instructions, 79 % of its budget of 100 M: it costs less, so hold that", holds: false },
    { line: "other: 5 M instructions, and no budget", holds: false },
  ]);
});
