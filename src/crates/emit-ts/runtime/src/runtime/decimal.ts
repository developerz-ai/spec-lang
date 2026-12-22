// The spec-lang runtime of the TypeScript printer: `Decimal[s]`, a whole number of units of its last digit.

import type { Int } from "./int.ts";
import { once, WholeType } from "./types.ts";

export class DecimalType extends WholeType {
  readonly key: string;
  constructor(readonly scale: number) {
    super();
    this.key = `Decimal[${scale}]`;
  }
  /** Every digit: `19.90`. */
  show(v: Int): string {
    return withPoint(v, this.scale);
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
