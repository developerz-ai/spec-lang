// The spec-lang runtime of the TypeScript printer: a decimal nobody has rounded yet, an exact fraction.

import { withPoint } from "./decimal.ts";
import { fail, stop } from "./failure.ts";
import { fits, type Int } from "./int.ts";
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
  private static of(num: bigint, den: bigint): Exact {
    const common = den < 0n ? -gcd(num, -den) : gcd(num, den);
    return new Exact(fits(num / common), fits(den / common));
  }

  /** `n / 10^scale`: a decimal with that many digits. */
  static decimal(n: Int, scale: number): Exact {
    return Exact.of(n, 10n ** BigInt(scale));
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
