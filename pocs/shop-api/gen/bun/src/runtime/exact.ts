// The spec-lang runtime of the TypeScript printer: a decimal nobody has rounded yet, an exact fraction.

import { withPoint } from "./decimal.ts";
import { fail, stop } from "./failure.ts";
import { fits, type Int, isInt } from "./int.ts";
import { divRound, type Mode } from "./rounding.ts";
import { Type } from "./types.ts";

function gcd(a: bigint, b: bigint): bigint {
  let [x, y] = [a < 0n ? -a : a, b];
  while (y !== 0n) [x, y] = [y, x % y];
  return x;
}

/** Reduced, its denominator above 0, so two equal ones have equal parts. A part that is no Int stops the check. */
export class Exact {
  private constructor(
    readonly num: Int,
    readonly den: Int,
  ) {}

  /** `num / den`, `den` not 0. */
  static of(num: bigint, den: bigint): Exact {
    return Exact.within(num, den) ?? stop("E-RUNTIME", "a fraction with a part that does not fit an Int");
  }

  /** `num / den`, `den` not 0; none when a part is no Int. */
  static within(num: bigint, den: bigint): Exact | undefined {
    const common = den < 0n ? -gcd(num, -den) : gcd(num, den);
    const [n, d] = [num / common, den / common];
    return isInt(n) && isInt(d) ? new Exact(n, d) : undefined;
  }

  /** `n / 10^scale`: a decimal with that many digits. */
  static decimal(n: Int, scale: number): Exact {
    return Exact.of(n, 10n ** BigInt(scale));
  }

  /** The value of a Float, to its last digit; a NaN or an infinity fails `NotFinite`. */
  static float(x: number): Exact {
    if (!Number.isFinite(x)) fail("NotFinite");
    let [whole, places] = [x, 0n];
    // Twice a Float with digits behind its point is one with a binary digit less there.
    for (; !Number.isInteger(whole); places++) whole *= 2;
    return Exact.of(BigInt(whole), 1n << places);
  }

  plus(other: Exact): Exact {
    return Exact.of(this.num * other.den + other.num * this.den, this.den * other.den);
  }

  minus(other: Exact): Exact {
    return Exact.of(this.num * other.den - other.num * this.den, this.den * other.den);
  }

  times(other: Exact): Exact {
    return Exact.of(this.num * other.num, this.den * other.den);
  }

  /** The quotient; 0 fails `DivByZero`. */
  over(other: Exact): Exact {
    return other.num === 0n ? fail("DivByZero") : Exact.of(this.num * other.den, this.den * other.num);
  }

  pow(n: Int): Exact {
    if (n < 0n) stop("E-CLAIM", "a negative exponent");
    // Only 0, 1 and -1 have a power past these.
    const small = this.den === 1n && this.num >= -1n && this.num <= 1n;
    const times = n <= 128n ? n : small ? 128n + (n % 2n) : 128n;
    return new Exact(fits(this.num ** times), fits(this.den ** times));
  }

  negated(): Exact {
    return new Exact(fits(-this.num), this.den);
  }

  abs(): Exact {
    return this.num < 0n ? this.negated() : this;
  }

  min(other: Exact): Exact {
    return other.compare(this) < 0 ? other : this;
  }

  max(other: Exact): Exact {
    return other.compare(this) > 0 ? other : this;
  }

  /** The value pulled into `lo..=hi`. */
  clamp(lo: Exact, hi: Exact): Exact {
    if (lo.compare(hi) > 0) stop("E-TYPE-MISMATCH", "`clamp` with lo above hi");
    return this.max(lo).min(hi);
  }

  /** By value: negative, zero or positive. */
  compare(other: Exact): number {
    const [a, b] = [this.num * other.den, other.num * this.den];
    return a < b ? -1 : a > b ? 1 : 0;
  }

  /** A decimal with `scale` digits. */
  round(scale: number, mode: Mode): Int {
    return divRound(this.num * 10n ** BigInt(scale), this.den, mode);
  }

  /** `1.075` where the digits end, else the fraction: `1/3`. */
  toString(): string {
    let [rest, scale] = [this.den, 0];
    // As many digits as there are 2s or 5s in the denominator, whichever are more.
    for (const prime of [2n, 5n]) {
      let count = 0;
      for (; rest % prime === 0n; rest /= prime) count++;
      scale = Math.max(scale, count);
    }
    if (rest !== 1n) return `${this.num}/${this.den}`;
    return withPoint((this.num * 10n ** BigInt(scale)) / this.den, scale);
  }
}

export class ExactType extends Type<Exact> {
  readonly key = "Decimal";
  compare(a: Exact, b: Exact): number {
    return a.compare(b);
  }
  show(v: Exact): string {
    return v.toString();
  }
}

export const exact = new ExactType();

export function sumExact(xs: readonly Exact[]): Exact {
  return xs.reduce((total, x) => total.plus(x), Exact.decimal(0n, 0));
}
