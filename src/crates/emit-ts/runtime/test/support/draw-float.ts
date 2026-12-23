// Draws of floats, and of ranges of them.

import * as rt from "../../src/runtime/index.ts";
import { bare } from "./bare.ts";
import type { Digits, Drawing } from "./seen.ts";

/** No number, no end, the least and the greatest one, and where the whole numbers end that a Float holds. */
const ODD: readonly number[] = [
  Number.NaN,
  Number.POSITIVE_INFINITY,
  Number.NEGATIVE_INFINITY,
  Number.MIN_VALUE,
  Number.MAX_VALUE,
  2 ** 53,
];

export const floats: Drawing<"floats"> = {
  kind: "floats",
  draws: (type) => bare(type) instanceof rt.FloatType,
  number: (_, v) => (Number.isFinite(v) ? (v as number) : undefined),
  fresh: (type, draw) => (type instanceof rt.BoundedType ? inRange(draw, type.range) : float(draw)),
};

function float(draw: Digits): number {
  const { rng } = draw;
  const way = rng.below(16);
  if (way === 0) return 0;
  if (way === 1) return rng.pick(ODD) ?? 0;
  if (way < 4) return Number(rng.between(-10n, 10n));
  if (way < 9) return near(draw) ?? part(draw);
  if (way < 13) return part(draw);
  if (way === 13) return Number(rng.between(-1000n, 1000n)) / 2 ** rng.below(11);
  const size = Number(rng.between(1n << 52n, (1n << 53n) - 1n)) * 2 ** Number(rng.between(-80n, 20n));
  return rng.chance(1, 2) ? -size : size;
}

function part({ rng }: Digits): number {
  return Number(rng.between(-1000n, 1000n)) / 10 ** rng.below(4);
}

/** A known one, a neighbour of it, a multiple, a distance. */
function near(draw: Digits): number | undefined {
  const x = draw.known("floats");
  if (x === undefined) return undefined;
  const way = draw.rng.below(8);
  if (way === 0) return x - (draw.known("floats") ?? 0);
  if (way === 1) return x * Number(draw.rng.between(2n, 50n));
  if (way < 5) return x;
  if (way === 5) return before(x);
  return way === 6 ? after(x) : x + 1;
}

/** An end, one beside an end, one near a known one, or a share of the way from one end to the other. */
function inRange(draw: Digits, range: rt.RangeOf<number>): number {
  const { rng } = draw;
  const [lo, hi] = [range.lo, range.inclusive ? range.hi : before(range.hi)];
  const way = rng.below(16);
  let x: number | undefined;
  if (way < 3) x = rng.pick([lo, hi, after(lo), before(hi)]);
  else if (way < 7) x = near(draw);
  if (x !== undefined && lo <= x && x <= hi) return x;
  return Math.min(lo + (hi - lo) * (Number(rng.between(0n, 1000n)) / 1000), hi);
}

/** The next Float above `x`, which is finite. */
function after(x: number): number {
  const bits = new DataView(new ArrayBuffer(8));
  // A zero may have a sign, which a sum with 0 takes away.
  bits.setFloat64(0, x + 0);
  bits.setBigInt64(0, bits.getBigInt64(0) + (x < 0 ? -1n : 1n));
  return bits.getFloat64(0) + 0;
}

function before(x: number): number {
  return -after(-x);
}
