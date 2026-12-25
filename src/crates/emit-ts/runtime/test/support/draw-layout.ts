// Draws of a layout some of whose parts say how large others are: `slots: Array[u16, count]`, `body: Bytes[size]`,
// `rest: Rest`.

import * as rt from "../../src/runtime/index.ts";
import { sizedBytes } from "./draw-bytes.ts";
import { Exhausted, TRIES } from "./generate.ts";
import type { Digits, Drawing } from "./seen.ts";

/** How the parts of a layout share its room; a field is named by its place. */
export interface Layout {
  /** The bytes that they share; without it as many as they come to. */
  readonly room?: number;
  /** Each field whose size another says: that one, and the bytes of one item. */
  readonly counted: Readonly<Record<number, readonly [count: number, each: number]>>;
  /** The field that takes what is left. */
  readonly rest?: number;
}

export const measured = (layouts: Readonly<Record<string, Layout>>): Drawing<"ints"> => ({
  kind: "ints",
  draws: (type) => type instanceof rt.RecordType && layouts[type.qualified] !== undefined,
  number: () => undefined,
  fresh: (type, draw) => {
    const of = type as rt.RecordType<unknown>;
    const layout = layouts[of.qualified] ?? { counted: {} };
    for (let i = 0; i < TRIES; i++) {
      const made = shared(of.fields, layout, draw);
      if (made !== undefined) return made;
    }
    throw new Exhausted(`no value of \`${of.key}\` found in ${TRIES} tries`);
  },
});

/** Field by field: how many there are as a collection has items, as far as there is room; then so many, and what is left. */
function shared(fields: readonly rt.Field[], layout: Layout, draw: Digits): Record<string, unknown> | undefined {
  const made: Record<string, unknown> = {};
  let left = layout.room ?? Number.POSITIVE_INFINITY;
  for (const [i, f] of fields.entries()) {
    const [count] = layout.counted[i] ?? [];
    const counts = Object.values(layout.counted).filter(([of]) => of === i);
    const v = draw.under(f.labels ?? 0, () => {
      const plain = unclaimed(f.type);
      if (count !== undefined) {
        const n = Number(made[fields[count]?.prop ?? ""]);
        return plain instanceof rt.ListType ? draw.enclosed(n, () => draw.value(plain.of)) : exactly(n, draw);
      }
      if (i === layout.rest && layout.room !== undefined) return exactly(left, draw);
      if (counts.length === 0) return draw.value(f.type);
      const each = counts.reduce((sum, [, bytes]) => sum + bytes, 0);
      const fits = each === 0 ? Number.POSITIVE_INFINITY : Math.floor(left / each);
      const n = Math.min(draw.count(), fits, Number((plain as rt.WordType).hi));
      left -= n * each;
      return BigInt(n);
    });
    const isShared = count !== undefined || i === layout.rest || counts.length > 0;
    if (isShared && f.type.conform(v) !== undefined) return undefined;
    made[f.prop] = v;
  }
  return made;
}

/** So many bytes: one that is there is brought to that size. */
const exactly = (n: number, draw: Digits) => sizedBytes.fresh(rt.sized(rt.bytes, n, n), draw);

/** The type without its names and the claims on all of it. */
function unclaimed(type: rt.Type): rt.Type {
  if (type instanceof rt.WhereType) return unclaimed(type.base);
  return type instanceof rt.AliasType ? unclaimed(type.of) : type;
}
