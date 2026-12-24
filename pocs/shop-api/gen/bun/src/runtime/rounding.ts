// The spec-lang runtime of the TypeScript printer: the six ways back to a whole number.

import { fail } from "./failure.ts";
import { fits, type Int } from "./int.ts";
import { oneOf, variant } from "./types.ts";

const MODES = ["floor", "ceil", "trunc", "away", "half_even", "half_away"] as const;

/** How a quotient is rounded: `Rounding`'s variants, by name. */
export type Mode = (typeof MODES)[number];

export type Rounding = { readonly kind: Mode };

export const Rounding = oneOf<Rounding>("core.Rounding", () => MODES.map((m) => variant(m)));

/**
 * Whether the size of a number moves one up when what follows its whole part is cut off. `half` says how that part,
 * which is not 0, compares with a half: negative, 0 or positive.
 */
export function movesUp(mode: Mode, negative: boolean, odd: boolean, half: number): boolean {
  switch (mode) {
    case "floor":
      return negative;
    case "ceil":
      return !negative;
    case "trunc":
      return false;
    case "away":
      return true;
    case "half_even":
      return half > 0 || (half === 0 && odd);
    case "half_away":
      return half >= 0;
  }
}

/** The exact quotient `a / b`, rounded; `b` of 0 fails `DivByZero`. */
export function divRound(a: bigint, b: bigint, mode: Mode): Int {
  if (b === 0n) fail("DivByZero");
  const whole = a / b;
  const rest = a % b;
  if (rest === 0n) return fits(whole);
  const negative = a < 0n !== b < 0n;
  const [twice, size] = [rest < 0n ? -2n * rest : 2n * rest, b < 0n ? -b : b];
  const half = twice < size ? -1 : twice > size ? 1 : 0;
  if (!movesUp(mode, negative, whole % 2n !== 0n, half)) return fits(whole);
  return fits(negative ? whole - 1n : whole + 1n);
}
