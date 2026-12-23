// The spec-lang runtime of the TypeScript printer: `Float`, a JS number.
// The language has one NaN, which equals itself and comes last, and one zero. A zero of JavaScript that has a sign shows
// it only when something is divided by it, so `+`, `-` and `*` are the native ones.

import { fail, stop, turn } from "./failure.ts";
import { fits, type Int } from "./int.ts";
import { type Mode, movesUp } from "./rounding.ts";
import { Type } from "./types.ts";

export class FloatType extends Type<number> {
  readonly key = "Float";
  compare(a: number, b: number): number {
    if (a < b) return -1;
    if (a > b) return 1;
    return a === b ? 0 : Number(Number.isNaN(a)) - Number(Number.isNaN(b));
  }
  /** The shortest digits that read back, with a point or an exponent. */
  show(v: number): string {
    if (Number.isNaN(v)) return "nan";
    if (!Number.isFinite(v)) return v > 0 ? "inf" : "-inf";
    const digits = String(v).replace("e+", "e");
    return /[.e]/.test(digits) ? digits : `${digits}.0`;
  }
}

export const float = new FloatType();

export function divide(a: number, b: number): number {
  return b === 0 ? a / 0 : a / b;
}

/** The smaller; a NaN is the greatest number. */
export function minFloat(a: number, b: number): number {
  return float.compare(b, a) < 0 ? b : a;
}

/** The value pulled into `lo..=hi`; a NaN is the greatest number. */
export function clampFloat(x: number, lo: number, hi: number): number {
  if (float.compare(lo, hi) > 0) stop("E-TYPE-MISMATCH", "`clamp` with lo above hi");
  return minFloat(Math.max(x, lo), hi);
}

/** `x` multiplied `n` times, each product rounded. */
export function powFloat(x: number, n: Int): number {
  if (n < 0n) stop("E-CLAIM", "a negative exponent");
  let power = 1;
  for (let i = 0n; i < n; i++) {
    turn();
    power *= x;
  }
  return power;
}

/** The Float nearest to the exact `a / b`; `b` of 0 gives an infinity or NaN by the sign of `a`. */
export function ratio(a: Int, b: Int): number {
  if (a === 0n || b === 0n) return divide(Math.sign(Number(a)), Number(b));
  const [x, y] = [a < 0n ? -a : a, b < 0n ? -b : b];
  // At least 64 bits of the quotient; the last of them says whether anything follows, which breaks a tie.
  const shift = Math.max(0, 65 + bits(y) - bits(x));
  const scaled = x << BigInt(shift);
  const quotient = scaled / y;
  const size = Number(scaled % y === 0n ? quotient : quotient | 1n) / 2 ** shift;
  return a < 0n === b < 0n ? size : -size;
}

/** How many binary digits a number above 0 has. */
function bits(n: bigint): number {
  return n.toString(2).length;
}

/** The exact value, rounded; a NaN or an infinity fails `NotFinite`. */
export function roundFloat(x: number, mode: Mode): Int {
  if (!Number.isFinite(x)) fail("NotFinite");
  const whole = Math.trunc(x);
  const rest = Math.abs(x - whole);
  const up = rest > 0 && movesUp(mode, x < 0, whole % 2 !== 0, rest - 0.5);
  return fits(BigInt(up ? whole + Math.sign(x) : whole));
}

/** The sum in one fixed order: that of the first items, the largest power of two below the length, and of the others. */
export function sumFloats(xs: readonly number[], from = 0, to: number = xs.length): number {
  if (to - from <= 1) return xs[from] ?? 0;
  let first = 1;
  while (first * 2 < to - from) first *= 2;
  return sumFloats(xs, from, from + first) + sumFloats(xs, from + first, to);
}
