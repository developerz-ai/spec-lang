// The spec-lang runtime of the TypeScript printer: `Decimal[s]`, a whole number of units of its last digit.

import type { Int } from "./int.ts";
import { once, WholeType, type Worded } from "./types.ts";

/** So many always have room in the numbers of every language that is printed. */
const DIGITS = 38;

export class DecimalType extends WholeType implements Worded<Int> {
  readonly key: string;
  constructor(readonly scale: number) {
    super();
    this.key = `Decimal[${scale}]`;
  }
  /** Every digit: `19.90`. */
  show(v: Int): string {
    return withPoint(v, this.scale);
  }
  text(v: Int): string {
    return this.show(v);
  }
  /** `19.9` and `20` are what `19.90` and `20.00` are; a digit that has no place is none. */
  read(word: string): Int | undefined {
    const [, whole, part = ""] = /^(-?(?:0|[1-9][0-9]*))(?:\.([0-9]+))?$/.exec(word) ?? [];
    if (whole === undefined || part.length > this.scale) return undefined;
    if (whole.replace("-", "").length + this.scale > DIGITS) return undefined;
    return BigInt(`${whole}${part.padEnd(this.scale, "0")}`);
  }
}

export function decimal(scale: number): DecimalType {
  return once(`Decimal[${scale}]`, () => new DecimalType(scale));
}

/** `n / 10^scale`, all its digits written. */
export function withPoint(n: bigint, scale: number): string {
  if (scale === 0) return n.toString();
  const digits = (n < 0n ? -n : n).toString().padStart(scale + 1, "0");
  return `${n < 0n ? "-" : ""}${digits.slice(0, -scale)}.${digits.slice(-scale)}`;
}
