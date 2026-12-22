// The printed program behind the page: one world, and each question and edit handed to the function that answers it.
// Rows and columns are numbers here and big ones there; nothing else is translated and nothing is decided.

import { Out } from "../gen/bun/src/lib/pipe/out.ts";
import { World } from "../gen/bun/src/machine.ts";
import * as rt from "../gen/bun/src/runtime/index.ts";
import * as book from "../gen/bun/src/sheet/book.ts";
import * as cell from "../gen/bun/src/sheet/cell.ts";
import * as csv from "../gen/bun/src/sheet/csv.ts";

export type Place = { readonly row: number; readonly col: number };
export type Block = { readonly top: number; readonly left: number; readonly bottom: number; readonly right: number };
export type Line = "row" | "column";

export const ROWS = Number(cell.lastRow);
export const COLUMNS = Number(cell.lastCol);

const at = (p: Place): cell.Cell => ({ row: BigInt(p.row), col: BigInt(p.col) });

export const nameOf = (p: Place): string => cell.name(at(p));
export const lettersOf = (column: number): string => cell.letters(BigInt(column));

export class Sheet {
  private readonly world = new World({ out: new Out() });

  shown(p: Place): string {
    return book.shown(this.world, at(p));
  }

  entry(p: Place): string {
    return book.entry(this.world, at(p));
  }

  /** What kind of value the cell has, as the program names it: `Num`, `Str`, `Flag`, `Bad`; `Empty` when there is none. */
  kind(p: Place): string {
    const value = this.world.values.get(at(p));
    return value.kind === "Some" ? value.value.kind : "Empty";
  }

  readFrom(p: Place): Block[] {
    return book.readFrom(this.world, at(p)).map((b) => ({
      top: Number(b.top),
      left: Number(b.left),
      bottom: Number(b.bottom),
      right: Number(b.right),
    }));
  }

  /** Each edit gives nothing when it was made, or the name of its refusal. */
  put(p: Place, typed: string): string | null {
    return refusal(() => book.put(this.world, at(p), typed));
  }

  insert(line: Line, p: Place): string | null {
    return refusal(() => book.insert(this.world, lineAt(line, p)));
  }

  delete(line: Line, p: Place): string | null {
    return refusal(() => book.delete_(this.world, lineAt(line, p)));
  }

  undo(): string | null {
    return refusal(() => book.undo(this.world));
  }

  redo(): string | null {
    return refusal(() => book.redo(this.world));
  }

  open(text: string): string | null {
    return refusal(() => book.open(this.world, csv.read(text)));
  }

  save(asTyped: boolean): string {
    return csv.write(book.table(this.world, asTyped));
  }
}

function lineAt(line: Line, p: Place): cell.Line {
  return line === "row" ? { kind: "Row", row: BigInt(p.row) } : { kind: "Col", col: BigInt(p.col) };
}

function refusal(edit: () => unknown): string | null {
  const end = rt.outcome(edit);
  return end.ok ? null : rt.failure.show(rt.failureValue(end.failure)).replace(/^fail /, "");
}
