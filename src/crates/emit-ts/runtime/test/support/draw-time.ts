// Draws of lengths of time, and of ranges of them.

import * as rt from "../../src/runtime/index.ts";
import type { Digits, Drawing } from "./seen.ts";

/** Nanoseconds in the units a length of time is written with, ascending. */
const UNITS: readonly bigint[] = [
  1n,
  1_000n,
  1_000_000n,
  1_000_000_000n,
  60_000_000_000n,
  3_600_000_000_000n,
  86_400_000_000_000n,
];

export const times: Drawing = {
  numbers: (type) => (type instanceof rt.TimeType || rangeOf(type) !== undefined ? "times" : undefined),
  fresh(type, draw) {
    const range = rangeOf(type);
    return range === undefined ? time(draw) : draw.range(range.lo, range.inclusive ? range.hi : range.hi - 1n, "times");
  },
};

function rangeOf(type: rt.Type): rt.RangeOf<bigint> | undefined {
  if (!(type instanceof rt.BoundedType && type.range.of instanceof rt.TimeType)) return undefined;
  return type.range as rt.RangeOf<bigint>;
}

/** None, one near a known one, a few of a unit, before the beginning, or of any magnitude. */
function time(draw: Digits): bigint {
  const way = draw.rng.below(16);
  if (way < 2) return 0n;
  if (way < 9) return draw.near("times") ?? few(draw);
  if (way < 14) return few(draw);
  return way === 14 ? -few(draw) : draw.magnitude();
}

/** One to sixty of one unit of time. */
function few({ rng }: Digits): bigint {
  return (rng.pick(UNITS) ?? 1n) * rng.between(1n, 60n);
}
