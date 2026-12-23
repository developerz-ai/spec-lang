// The spec-lang runtime of the TypeScript printer: `u8` to `i64`, whole numbers of a fixed width.

import { stop } from "./failure.ts";
import type { Int } from "./int.ts";
import { WholeType } from "./types.ts";

export class WordType extends WholeType {
  readonly lo: Int;
  readonly hi: Int;
  constructor(
    readonly key: string,
    readonly bits: number,
    readonly signed: boolean,
  ) {
    super();
    const values = 1n << BigInt(bits);
    this.lo = signed ? -values / 2n : 0n;
    this.hi = this.lo + values - 1n;
  }
  show(v: Int): string {
    return `${v}${this.key}`;
  }
  override conform(v: Int): string | undefined {
    return v >= this.lo && v <= this.hi ? undefined : `${v} does not fit ${this.key}`;
  }
}

export const u8 = new WordType("u8", 8, false);
export const u16 = new WordType("u16", 16, false);
export const u32 = new WordType("u32", 32, false);
export const u64 = new WordType("u64", 64, false);
export const i8 = new WordType("i8", 8, true);
export const i16 = new WordType("i16", 16, true);
export const i32 = new WordType("i32", 32, true);
export const i64 = new WordType("i64", 64, true);

/** The low `bits` bits of the exact `a ^ n`. */
export function wrapPow(a: Int, n: Int, bits: number, signed: boolean): Int {
  if (n < 0n) stop("E-CLAIM", "a negative exponent");
  let [power, square] = [1n, a];
  for (let left = n; left > 0n; left >>= 1n) {
    if (left % 2n === 1n) power = BigInt.asUintN(bits, power * square);
    square = BigInt.asUintN(bits, square * square);
  }
  return signed ? BigInt.asIntN(bits, power) : BigInt.asUintN(bits, power);
}

/** `n`, which must number one of the `bits` bits of a word. */
function place(n: Int, bits: number): Int {
  return n >= 0n && n < BigInt(bits) ? n : stop("E-CLAIM", `a shift that is none for a word of ${bits} bits`);
}

/** The low `bits` bits of `a * 2^b`. */
export function wrapShl(a: Int, b: Int, bits: number, signed: boolean): Int {
  const moved = a << place(b, bits);
  return signed ? BigInt.asIntN(bits, moved) : BigInt.asUintN(bits, moved);
}

/** `floor(a / 2^b)`. */
export function wrapShr(a: Int, b: Int, bits: number): Int {
  return a >> place(b, bits);
}

/** The low `bits` bits as digits, the highest first. */
function digits(n: Int, bits: number): string {
  return BigInt.asUintN(bits, n).toString(2).padStart(bits, "0");
}

/** The 0s above the highest 1; of 0, `bits`. */
export function leadingZeros(n: Int, bits: number): Int {
  return BigInt(digits(n, bits).search(/1|$/));
}

/** The 0s below the lowest 1; of 0, `bits`. */
export function trailingZeros(n: Int, bits: number): Int {
  return BigInt(bits - 1 - digits(n, bits).lastIndexOf("1"));
}

export function countOnes(n: Int, bits: number): Int {
  return BigInt(digits(n, bits).replaceAll("0", "").length);
}
