// Draws of lengths of time, and of ranges of them.

import * as rt from "../../src/runtime/index.ts";
import { bare } from "./bare.ts";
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

export const times: Drawing<"times"> = {
  kind: "times",
  draws: (type) => bare(type) instanceof rt.TimeType,
  number: (_, v) => v as bigint,
  fresh: (type, draw) =>
    type instanceof rt.BoundedType ? draw.range(type.range, () => draw.near("times")) : time(draw),
};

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
