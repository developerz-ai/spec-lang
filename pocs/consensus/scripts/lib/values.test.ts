import { expect, test } from "bun:test";
import { read } from "./values.ts";

test("a call as the toolchain prints it", () => {
  expect(read("happens(Deliver(3, keep: true), arrivals: [0, 12])")).toEqual({
    name: "happens",
    args: [{ name: "Deliver", args: [3n, true] }, [0n, 12n]],
  });
  expect(read("[]")).toEqual([]);
});

test("what is no value is refused with its place", () => {
  expect(() => read("TimeOut(1")).toThrow('"," or ")" expected at 9');
  expect(() => read("[1 2]")).toThrow("expected at 3");
  expect(() => read("1 2")).toThrow("the end expected");
});
