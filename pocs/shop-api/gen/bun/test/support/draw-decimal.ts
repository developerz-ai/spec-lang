// Draws of decimals and of money: of so many digits, in units of the last one, or a fraction that nobody rounded.

import * as rt from "../../src/runtime/index.ts";
import { bare } from "./bare.ts";
import type { Digits, Drawing } from "./seen.ts";

declare module "./seen.ts" {
  interface Numbers {
    /** Decimals and money, whatever their digits and their currency. */
    readonly amounts: rt.Exact;
  }
}

const HUNDREDTH = rt.Exact.decimal(1n, 2);

export const amounts: Drawing<"amounts"> = {
  kind: "amounts",
  draws(type) {
    const of = bare(type);
    return of instanceof rt.DecimalType || of instanceof rt.ExactType;
  },
  number(type, v) {
    const of = bare(type);
    return of instanceof rt.DecimalType ? rt.Exact.decimal(v as bigint, of.scale) : (v as rt.Exact);
  },
  fresh(type, draw) {
    const of = bare(type);
    if (!(of instanceof rt.DecimalType)) return fraction(draw);
    if (type instanceof rt.BoundedType) return draw.range(type.range, () => nearUnits(draw, of.scale));
    return units(draw, of.scale);
  },
};

/** None, one near a known one, a few cents or a few whole ones, less than nothing, or of any magnitude. */
function units(draw: Digits, scale: number): bigint {
  const way = draw.rng.below(16);
  if (way < 2) return 0n;
  if (way < 9) return nearUnits(draw, scale) ?? few(draw, scale);
  if (way < 13) return few(draw, scale);
  return way === 13 ? -few(draw, scale) : draw.magnitude();
}

function few({ rng }: Digits, scale: number): bigint {
  const n = rng.between(1n, 100n);
  return rng.chance(1, 2) ? n * 10n ** BigInt(Math.min(scale, 30)) : n;
}

/** What `units` draws, and a quotient of two small numbers. */
function fraction(draw: Digits): rt.Exact {
  const { rng } = draw;
  const way = rng.below(16);
  if (way < 2) return rt.Exact.of(0n, 1n);
  if (way < 9) return near(draw, HUNDREDTH) ?? part(draw);
  if (way < 12) return part(draw);
  if (way === 12) return part(draw).negated();
  if (way < 15) return rt.Exact.of(rng.between(-20n, 20n), rng.between(1n, 12n));
  return rt.Exact.decimal(draw.magnitude(), rng.below(4));
}

function part({ rng }: Digits): rt.Exact {
  return rt.Exact.decimal(rng.between(1n, 100n), rng.below(4));
}

/** One near a known amount, cut to `scale` digits. */
function nearUnits(draw: Digits, scale: number): bigint | undefined {
  const n = near(draw, rt.Exact.decimal(1n, scale));
  if (n === undefined) return undefined;
  const scaled = n.num * 10n ** BigInt(scale);
  const whole = scaled / n.den;
  const units = scaled < whole * n.den ? whole - 1n : whole;
  return rt.isInt(units) ? units : undefined;
}

/** An amount a program may treat in a way of its own: a known one, one a step beside it, a multiple, a distance. */
function near(draw: Digits, step: rt.Exact): rt.Exact | undefined {
  const n = draw.known("amounts");
  if (n === undefined) return undefined;
  const way = draw.rng.below(8);
  if (way === 0) return sum(n, draw.known("amounts") ?? step, -1n);
  if (way === 1) return rt.Exact.within(n.num * draw.rng.between(2n, 50n), n.den);
  if (way < 5) return n;
  return sum(n, step, way === 5 ? -1n : 1n);
}

/** `a + times * b`; none when a part of it is no Int. */
function sum(a: rt.Exact, b: rt.Exact, times: bigint): rt.Exact | undefined {
  return rt.Exact.within(a.num * b.den + times * b.num * a.den, a.den * b.den);
}
