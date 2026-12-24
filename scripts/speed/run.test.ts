import { expect, test } from "bun:test";
import { counted, judged } from "./run.ts";

test("the count is read from what cachegrind says", () => {
  expect(counted("==12== \n==12== I refs:        1,234,567,890\n")).toBe(1_234_567_890);
  expect(counted("valgrind: no such file")).toBeUndefined();
});

test("above its budget and far below it a program is named, near it none is", () => {
  const budget = { chess: 100, sheet: 100, todo: 100 };
  expect(judged(budget, { chess: 110, sheet: 80, todo: 100 })).toEqual([]);
  expect(judged(budget, { chess: 111 })).toEqual(["chess: 111 M instructions, 111 % of its budget of 100 M: it costs more"]);
  expect(judged(budget, { sheet: 79 })).toEqual(["sheet: 79 M instructions, 79 % of its budget of 100 M: it costs less, so hold that"]);
  expect(judged(budget, { other: 5 })).toEqual(["other: 5 M instructions, and no budget"]);
});
