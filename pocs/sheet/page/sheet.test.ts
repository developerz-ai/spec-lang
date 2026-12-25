// The page's bridge: what it asks of the printed program comes back as the page draws it.
import { expect, test } from "bun:test";
import example from "./example.csv" with { type: "text" };
import { COLUMNS, lettersOf, nameOf, ROWS, Sheet } from "./sheet.ts";

const A1 = { row: 1, col: 1 };
const B1 = { row: 1, col: 2 };

test("an edit shows in the cells that read it, and undo takes it back", () => {
  const sheet = new Sheet();
  expect(sheet.open("2,=A1*3\n")).toBeNull();
  expect([sheet.shown(B1), sheet.kind(B1), sheet.entry(B1)]).toEqual(["6", "Num", "=A1*3"]);
  expect(sheet.put(A1, "5")).toBeNull();
  expect(sheet.shown(B1)).toBe("15");
  expect(sheet.undo()).toBeNull();
  expect(sheet.shown(B1)).toBe("6");
  expect(sheet.redo()).toBeNull();
  expect(sheet.save(false)).toBe("5,15\r\n");
});

// Worked out apart from the sheet: price times sold, what they come to, and what each is of that.
test("the sheet it opens with is worth what it says", () => {
  const sheet = new Sheet();
  expect(sheet.open(example)).toBeNull();
  expect(sheet.save(false).split("\r\n")).toEqual([
    "Bread,Price,Sold,Takings,Share",
    "Rye,3.2,14,44.8,20.1%",
    "Wheat,2.8,31,86.8,39%",
    "Spelt,4.1,9,36.9,16.6%",
    "Rolls,0.45,120,54,24.3%",
    ",,,,",
    "Total,,174,222.5,",
    "Average price,1.2787356322,,,",
    "Best day?,yes,,,",
    "",
  ]);
});

test("an arrow comes from each block a formula reads", () => {
  const sheet = new Sheet();
  sheet.open(",,=SUM(A1:B1)+A2\n");
  expect(sheet.readFrom({ row: 1, col: 3 })).toEqual([
    { top: 1, left: 1, bottom: 1, right: 2 },
    { top: 2, left: 1, bottom: 2, right: 1 },
  ]);
  expect(sheet.readFrom(A1)).toEqual([]);
});

test("a refusal is its name, and the sheet stays as it was", () => {
  const sheet = new Sheet();
  sheet.open("1\n");
  expect(sheet.open('1"\n')).toBe("BadCsv(1)");
  expect(sheet.redo()).toBe("NothingToRedo");
  sheet.put({ row: ROWS, col: 1 }, "last");
  expect(sheet.insert("row", A1)).toBe("NoRoom");
  expect(sheet.save(true).startsWith("1\r\n")).toBe(true);
});

test("a line comes and goes under the names the page shows", () => {
  const sheet = new Sheet();
  sheet.open("1\n=A1\n");
  sheet.insert("row", A1);
  expect(sheet.entry({ row: 3, col: 1 })).toBe("=A2");
  sheet.delete("column", A1);
  expect(sheet.save(true)).toBe("");
  expect([nameOf({ row: 12, col: 28 }), lettersOf(COLUMNS)]).toEqual(["AB12", "ZZ"]);
});
