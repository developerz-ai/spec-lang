import { expect, test } from "bun:test";
import { orderOf } from "./order.ts";

test("of the calls on a store and what is said, the order is told", () => {
  const trace = [
    '7 write(1<pipe:[3]>, "a script\\n", 9) = 9',
    '12 write(6</t/box/.a.json.12.tmp>, "{}", 2) = 2',
    "12 fsync(6</t/box/.a.json.12.tmp>) = 0",
    '12 rename(".a.json.12.tmp", ".a.json") = 0',
    "12 fsync(5</t/box>) = 0",
    '12 write(9</t/other/.a.json.12.tmp.log>, "x", 1) = 1',
    '12 write(1</dev/null>, "done\\n", 5) = 5',
  ];
  expect(orderOf(trace.join("\n"), "/t/box/.a.json")).toBe("wfrds");
  expect(orderOf([...trace.slice(1, 4), trace[6]].join("\n"), "/t/box/.a.json")).toBe("wfrs");
});
