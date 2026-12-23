// The spec-lang runtime of the TypeScript printer: `Int`.
// `Int` is exact: a `bigint` of 128 bits, never a JS number. A result outside them stops the check where it is
// computed, so no operator that can make one is used bare; comparisons are the native ones.

import { fail, stop } from "./failure.ts";

export type Int = bigint;

const LEAST = -(1n << 127n);
const GREATEST = (1n << 127n) - 1n;

/** The most parts `shares` makes. */
const MOST_PARTS = 10_000_000n;

export function isInt(n: bigint): boolean {
  return n >= LEAST && n <= GREATEST;
}

function overflow(): never {
  stop("E-RUNTIME", "a result that does not fit an Int");
}

/** A result, which must be an Int. */
export function fits(n: bigint): Int {
  return isInt(n) ? n : overflow();
}

export function add(a: Int, b: Int): Int {
  return fits(a + b);
}

export function sub(a: Int, b: Int): Int {
  return fits(a - b);
}

export function mul(a: Int, b: Int): Int {
  return fits(a * b);
}

export function neg(a: Int): Int {
  return fits(-a);
}

/** Floored modulo: the result has the sign of the divisor (`-1 mod 4 == 3`). */
export function mod(a: Int, b: Int): Int {
  if (b === 0n) fail("DivByZero");
  // The quotient has to be an Int too.
  if (b === -1n) neg(a);
  const r = a % b;
  return r !== 0n && r < 0n !== b < 0n ? r + b : r;
}

/** `a ^ b`; a negative exponent has no Int result. */
export function pow(a: Int, b: Int): Int {
  if (b < 0n) stop("E-TYPE-MISMATCH", "a negative exponent");
  // Past these no power is an Int, and the exact one could take all memory.
  const most = a >= -1n && a <= 1n ? 0xffffffffn : 127n;
  return b > most ? overflow() : fits(a ** b);
}

/** `n` numbers that sum to `a`: the first of them are one further from 0 than the others. */
export function shares(a: Int, n: Int): readonly Int[] {
  if (n === 0n) fail("DivByZero");
  if (n < 0n) stop("E-CLAIM", "a negative number of parts");
  if (n > MOST_PARTS) stop("E-RUNTIME", "more than ten million parts");
  const [each, left] = [a / n, Number(a % n)];
  const more = each + (left < 0 ? -1n : 1n);
  return Array.from({ length: Number(n) }, (_, i) => (i < Math.abs(left) ? more : each));
}

/** `/` on Int is an open choice: the program says how to round. */
export function div(_a: Int, _b: Int): never {
  stop("E-OPEN", "`/` on Int is an open choice: write `a.div(b, floor)` or `a.div(b, trunc)`");
}

function natural(op: string, a: Int, b: Int): void {
  if (a < 0n || b < 0n) stop("E-TYPE-MISMATCH", `\`${op}\` on a negative Int`);
}

export function band(a: Int, b: Int): Int {
  natural("band", a, b);
  return a & b;
}

export function bor(a: Int, b: Int): Int {
  natural("bor", a, b);
  return a | b;
}

export function bxor(a: Int, b: Int): Int {
  natural("bxor", a, b);
  return a ^ b;
}

/** `a * 2^b`. */
export function shl(a: Int, b: Int): Int {
  natural("shl", a, b);
  return b > 127n ? overflow() : fits(a << b);
}

/** `floor(a / 2^b)`. */
export function shr(a: Int, b: Int): Int {
  natural("shr", a, b);
  return a >> b;
}

export function abs(a: Int): Int {
  if (a === LEAST) stop("E-TYPE-MISMATCH", "no `abs` of this Int");
  return a < 0n ? -a : a;
}

export function minInt(a: Int, b: Int): Int {
  return a <= b ? a : b;
}

export function maxInt(a: Int, b: Int): Int {
  return a >= b ? a : b;
}

/** The value pulled into `lo..=hi`. */
export function clamp(a: Int, lo: Int, hi: Int): Int {
  if (lo > hi) stop("E-TYPE-MISMATCH", "`clamp` with lo above hi");
  return a < lo ? lo : a > hi ? hi : a;
}
