import { afterAll, describe, expect, it } from "bun:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { mergeFiles } from "./rows.ts";

const dir = mkdtempSync(join(tmpdir(), "rows-"));
afterAll(() => rmSync(dir, { recursive: true }));

/** Merges three texts of rows, a head above them and a line below; gives the rows, or the conflicts there are. */
function merge(base: string[], ours: string[], theirs: string[], path = "a.md"): string[] | number {
  const [head, tail] = [
    ["| Name | Is |", "|---|---|"],
    ["", "End."],
  ];
  const [b, o, t] = [base, ours, theirs].map((rows, i) => {
    const file = join(dir, String(i));
    writeFileSync(file, `${[...head, ...rows, ...tail].join("\n")}\n`);
    return file;
  }) as [string, string, string];
  const { text, conflicts } = mergeFiles(b, o, t, path);
  if (conflicts > 0) {
    expect(text.match(/^<<<<<<< landed$/gm)).toHaveLength(conflicts);
    return conflicts;
  }
  const lines = text.split("\n");
  expect([lines.slice(0, 2), lines.slice(-3)]).toEqual([head, ["", "End.", ""]]);
  return lines.slice(2, -3);
}

const [x, y, a, b] = ["| x | 1 |", "| y | 2 |", "| a | 3 |", "| b | 4 |"];

describe("two sides of a table", () => {
  it("that each add a row in one place have both, wherever that is", () => {
    expect(merge([x], [x, a], [x, b])).toEqual([x, a, b]);
    expect(merge([x, y], [a, x, y], [b, x, y])).toEqual([a, b, x, y]);
    expect(merge([x, y], [x, a, y], [x, b, y])).toEqual([x, a, b, y]);
  });

  it("that change neighbours have both changes", () => {
    expect(merge([x, y], ["| x | 9 |", y], [x, "| y | 9 |"])).toEqual(["| x | 9 |", "| y | 9 |"]);
    expect(merge([x, y], [y, a], ["| x | 1 |", "| y | 9 |", b])).toEqual(["| y | 9 |", a, b]);
  });

  it("that change one row in two ways conflict, also when one takes it away", () => {
    expect(merge([x], ["| x | 8 |"], ["| x | 9 |"])).toBe(1);
    expect(merge([x, y], [y], ["| x | 9 |", y])).toBe(1);
    expect(merge([x, y], ["| x | 9 |", y], [y])).toBe(1);
    expect(merge([], ["| new | 8 |"], ["| new | 9 |"])).toBe(1);
  });

  it("that name one row anew in two ways conflict: it would be kept twice, saying two things", () => {
    const [none, ruby, ts] = ["| f; no printer | yes |", "| f; Ruby alone | yes |", "| f; TypeScript alone | yes |"];
    expect(merge([x, none, y], [x, ruby, y], [x, ts, y])).toBe(1);
    expect(merge([none], [ruby, a], [ts])).toBe(1);
    expect(merge([x, none, y], [x, ruby, y], [x, ruby, y, b])).toEqual([x, ruby, y, b]);
    expect(merge([x, none, y], [x, ruby, y], [x, none, "| y | 9 |"])).toEqual([x, ruby, "| y | 9 |"]);
    // One side only took it away: there is one new name for it.
    expect(merge([x, none, y], [x, ruby, y], [x, y])).toEqual([x, ruby, y]);
    expect(merge([x, none, y], [x, y], [x, ts, y])).toEqual([x, ts, y]);
  });

  it("that change one row alike, or both take it away, agree", () => {
    expect(merge([x], ["| x | 9 |", a], ["| x | 9 |", b])).toEqual(["| x | 9 |", a, b]);
    expect(merge([x, y], [y, a], [y, b])).toEqual([y, a, b]);
  });

  it("are told apart by the whole first cell, with a bar in a code span or behind a backslash", () => {
    const [span, other, bar] = ["| `a | b` | 1 |", "| `a | c` | 1 |", "| a \\| b | 1 |"];
    expect(merge([x], [x, span], [x, other])).toEqual([x, span, other]);
    expect(merge([x], [x, bar], [x, "| a | 1 |"])).toEqual([x, bar, "| a | 1 |"]);
    expect(merge([x, span], [x, "| `a | b` | 8 |"], [x, "| `a | b` | 9 |"])).toBe(1);
  });

  it("of llms.txt that renew the size of one page have the larger, and what one of them says anew", () => {
    const page = (size: number, says = "all of it"): string => `- [Tools](src/README.md): ${says} (${size} kB)`;
    const llms = (...sides: [string[], string[], string[]]) => merge(...sides, "llms.txt");
    expect(llms([page(154)], [page(160)], [page(207)])).toEqual([page(207)]);
    expect(llms([page(154)], [page(207)], [page(160, "more")])).toEqual([page(207, "more")]);
    expect(llms([page(154)], [page(160, "less")], [page(160, "more")])).toBe(1);
    expect(llms([page(154)], [], [page(160)])).toBe(1);
    const without = "- [Tools](src/README.md): all of it";
    expect([llms([page(154)], [without], [page(160)]), llms([page(154)], [page(160)], [without])]).toEqual([1, 1]);
  });

  it("stay a conflict when a line is no row, or a name stands twice", () => {
    expect(merge([x], [x, "text"], [x, b])).toBe(1);
    expect(merge([x], [x, a, a], [x, b])).toBe(1);
    expect(merge(["=======", x], ["=======", x, "one"], ["=======", x, "two"])).toBe(1);
  });

  it("of a program's `refused` are its sides: each language takes out its own", () => {
    const [why, ts, ruby] = ["# Two languages lack decimals.", "ts E-UNSUPPORTED", "ruby E-UNSUPPORTED"];
    const path = "src/corpus/f01-records/refused";
    expect(merge([why, ts, ruby], [why, ruby], [why, ts], path)).toEqual([why]);
    expect(merge([ts, ruby], ["ts E-PENDING", ruby], [ts], path)).toEqual(["ts E-PENDING"]);
    expect(merge([ts, ruby], ["ts E-PENDING", ruby], ["ts E-LAYOUT", ruby], path)).toBe(1);
    expect(merge([ts, ruby], [ruby], [ts], "src/corpus/f01-records/warns")).toBe(1);
  });

  it("of a .tsv have tabs between their cells", () => {
    expect(merge(["x\t1"], ["x\t1", "a\t2"], ["x\t1", "b\t3"], "expected.tsv")).toEqual(["x\t1", "a\t2", "b\t3"]);
    expect(merge(["x\t1"], ["x\t1", "a\t2"], ["x\t1", "b\t3"], "x.md")).toBe(1);
  });
});

describe("a printer's list of what it does not print yet", () => {
  const path = "src/crates/emit-ts/src/pending.rs";
  const listOf = (text: string): string[] => [...text.matchAll(/^ {4}(\w+),$/gm)].map(([, name = ""]) => name);

  /** The names after a merge, of lists between an import and a function that all sides have. */
  function names(...sides: [string[], string[], string[]]): string[] | number {
    const files = sides.map((side, i) => {
      const file = join(dir, `list${i}`);
      const list = side.map((name) => `    ${name},\n`).join("");
      writeFileSync(file, `use pending::*;\n\npub const PENDING: &[Form] = &[\n${list}];\n\nfn f() {}\n`);
      return file;
    }) as [string, string, string];
    const { text, conflicts } = mergeFiles(...files, path);
    if (conflicts > 0) return conflicts;
    expect(text.replace(/^ {4}\w+,\n/gm, "")).toBe("use pending::*;\n\npub const PENDING: &[Form] = &[\n];\n\nfn f() {}\n");
    return listOf(text);
  }

  it("loses what either side prints now, neighbours too, and stays in order", () => {
    expect(names(["a", "b", "c", "d"], ["a", "c", "d"], ["a", "b", "d"])).toEqual(["a", "d"]);
    expect(names(["a", "d"], ["a", "c", "d"], ["a", "b", "d"])).toEqual(["a", "b", "c", "d"]);
  });

  it("is merged by its names when one side has put it in another order", () => {
    expect(names(["d", "b", "a", "c"], ["a", "b", "c", "d"], ["d", "a", "c", "e"])).toEqual(["a", "c", "d", "e"]);
    expect(names(["d", "b", "a", "c"], ["d", "a", "c", "e"], ["a", "b", "c", "d"])).toEqual(["a", "c", "d", "e"]);
    expect(names(["b", "a", "c", "d"], ["d", "b", "a", "c"], ["b", "a", "d"])).toEqual(["d", "b", "a"]);
  });
});
