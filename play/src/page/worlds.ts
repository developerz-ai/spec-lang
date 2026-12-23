// Two worlds side by side: which rows of which places are new, gone or changed.

import type { Cell, Row, Shown, World } from "../engine/protocol.ts";

export type Change = "same" | "added" | "removed" | "changed";

/** One row of a place, as it was and as it is. */
export type Pair = { key?: string; change: Change; before?: Shown; after?: Shown };

export type Compared = { owner: string; name: string; holds: Cell["holds"]; rows: Pair[] };

export function compare(before: World, after: World): Compared[] {
  const old = new Map(before.map((c) => [place(c), c]));
  const now = new Set(after.map(place));
  // A place a library holds appears once it holds something, so either world can lack one.
  const all = [...after, ...before.filter((c) => !now.has(place(c)))];
  return all.map((cell) => {
    const was = old.get(place(cell))?.rows ?? [];
    const is = now.has(place(cell)) ? cell.rows : [];
    return { owner: cell.owner, name: cell.name, holds: cell.holds, rows: pairs(cell.holds, was, is) };
  });
}

function place(cell: Cell): string {
  return `${cell.owner}.${cell.name}`;
}

/** A map's and a list's rows match by key, a set's by value, and a place that holds one value has one row. */
function pairs(holds: Cell["holds"], was: Row[], is: Row[]): Pair[] {
  const id = (row: Row) => (holds === "set" ? row.value.text : (row.key ?? ""));
  const old = new Map(was.map((r) => [id(r), r]));
  const now = new Set(is.map(id));
  const present = is.map((row): Pair => {
    const before = old.get(id(row));
    if (!before) return { key: row.key, change: "added", after: row.value };
    return { key: row.key, change: before.value.text === row.value.text ? "same" : "changed", before: before.value, after: row.value };
  });
  const gone = was.filter((r) => !now.has(id(r))).map((r): Pair => ({ key: r.key, change: "removed", before: r.value }));
  return [...present, ...gone].sort((a, b) => order(a.key, b.key));
}

/** Rows with number keys stay in number order; the others keep the interpreter's order, which is the language's. */
function order(a: string | undefined, b: string | undefined): number {
  const [x, y] = [Number(a), Number(b)];
  return a === undefined || b === undefined || Number.isNaN(x) || Number.isNaN(y) ? 0 : x - y;
}
