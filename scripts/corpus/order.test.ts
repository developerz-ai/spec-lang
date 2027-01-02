import { expect, test } from "bun:test";
import { isHonest, isRight, orderOf } from "./order.ts";

const [STORE, OUTPUT] = ["/t/box/.a.json", "/t/box/.lines"];
const [write, flush, rename, folder, says] = [
  '12 write(6</t/box/.a.json.12.tmp>, "{}", 2) = 2',
  "12 fsync(6</t/box/.a.json.12.tmp>) = 0",
  '12 rename(".a.json.12.tmp", ".a.json") = 0',
  "12 fsync(5</t/box>)                     = 0",
  '12 write(1</t/box/.lines>, "a (b) = c\\n", 10) = 10',
];
const order = (...lines: string[]) => orderOf(lines.join("\n"), STORE, OUTPUT);
const EIO = "-1 EIO (Input/output error) (INJECTED)";

test("of the calls on a store and what is said, the order is told", () => {
  const others = [
    '7 write(1<pipe:[3]>, "of a command in a script\\n", 24) = 24',
    '12 write(9</t/other/.a.json.12.tmp.log>, "x", 1) = 1',
    '12 write(9</t/other/.a.json.12.tmp>, "x", 1) = 1',
    "12 fsync(9</t/other/box>) = 0",
    "12 +++ exited with 0 +++",
  ];
  expect(order(write, flush, rename, folder, ...others, says)).toBe("wfrds");
  expect(order(write, flush, rename, says)).toBe("wfrs");
});

test("a call that fails has not been made, and is seen", () => {
  expect(order(write, flush, rename, folder.replace(/0$/, EIO), says)).toBe("wfrDs");
  expect(order(write, flush.replace(/0$/, EIO), rename, folder, says)).toBe("wFrds");
  expect(order(write, flush, rename, folder, says.replace(/10$/, "-1 EPIPE (Broken pipe)"))).toBe("wfrdsS");
});

test("a flush or a rename of another new file is none of the one that was written", () => {
  const other = (line: string) => line.replaceAll(".12.tmp", ".13.tmp");
  expect(order(write, other(write), other(flush), rename, folder, says)).toBe("wwf?ds");
  expect(order(write, other(flush), rename, folder, says)).toBe("w?rds");
  expect(order(write, flush, other(rename), folder, says)).toBe("wf?ds");
  // By `renameat`, as some runtimes do it, and the next turn in a file of its own.
  const at = '12 renameat(AT_FDCWD</t/box>, "/t/box/.a.json.12.tmp", AT_FDCWD</t/box>, "/t/box/.a.json") = 0';
  expect(order(write, flush, at, folder, other(write), other(flush), other(at), folder, says)).toBe("wfrdwfrds");
  expect(order(write, flush, '12 rename(".a.json", ".a.json.old") = 0')).toBe("wf");
  expect(isRight("w?rds", 1)).toBe(false);
});

test("a rename is one over the store only where both its paths lead to it, by whatever folder", () => {
  const renames = (call: string) => order(write, flush, `12 ${call} = 0`, folder, says);
  for (const right of [
    'rename("./.a.json.12.tmp", "../box/.a.json")',
    'renameat(5</t/box>, ".a.json.12.tmp", 5</t/box>, ".a.json")',
    'renameat2(AT_FDCWD</t>, "box/.a.json.12.tmp", 5</t/box>, ".a.json", 0)',
  ])
    expect([right, renames(right)]).toEqual([right, "wfrds"]);
  for (const [other, is] of [
    ['rename(".a.json.12.tmp", "/t/other/.a.json")', "wfds"],
    ['renameat(AT_FDCWD</t/box>, ".a.json.12.tmp", 7</t/other>, ".a.json")', "wfds"],
    ['rename("/t/other/.a.json.12.tmp", ".a.json")', "wf?ds"],
    ['renameat(7</t/other>, ".a.json.12.tmp", 5</t/box>, ".a.json")', "wf?ds"],
  ] as const)
    expect([other, renames(other), isRight(renames(other), 1)]).toEqual([other, is, false]);
});

test("another process of the app has said something too soon", () => {
  const child = says.replace("12", "13").replace("write(1<", "write(4<");
  expect(order(child, write, flush, rename, folder)).toBe("swfrd");
  // While the folder is being flushed.
  const [begins, ends] = ["12 fsync(5</t/box> <unfinished ...>", "12 <... fsync resumed>)              = 0"];
  expect(order(write, flush, rename, begins, child, ends)).toBe("wfrsd");
  expect(order(write, flush, rename, begins, ends.replace(/0$/, EIO), child)).toBe("wfrDs");
  expect(order(write, flush, rename, folder, "13 write(1</t/box/.lines>, <unfinished ...>", '13 <... write resumed>"x", 1) = 1')).toBe(
    "wfrds",
  );
});

test("right is only what is said behind whole turns, and is seen when it is", () => {
  for (const right of ["wfrds", "wwfrdss", "wfrdswfrds", "wfrdwfrds"]) expect([right, isRight(right, 1)]).toEqual([right, true]);
  for (const wrong of ["", "wfrd", "s", "wfrs", "wfrsd", "swfrds", "wfrDs", "wfrDds", "Wfrds", "wfrdswfrs", "wfrdS"])
    expect([wrong, isRight(wrong, 1)]).toEqual([wrong, false]);
  // A call that answers nothing.
  expect([isRight("wfrdwfrd", 0), isRight("wfrds", 0)]).toEqual([true, false]);
});

test("a call in which something failed is done and says so, or says that it could not", () => {
  const is = (code: number | null, isNew: boolean, isDone: boolean, left: string[] = []) => isHonest({ code, isNew, left }, isDone);
  expect([is(0, true, true), is(3, false, false)]).toEqual([true, true]);
  expect([is(3, true, true), is(0, false, false), is(3, true, false), is(3, false, false, [".a.json.12.tmp"])]).toEqual(
    Array(4).fill(false),
  );
  // One that went on until the judge ended it, was killed or broke down leaves the store as it was, too.
  for (const code of [124, null, 1, 139]) expect([code, is(code, false, false)]).toEqual([code, false]);
});
