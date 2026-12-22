// The spec-lang runtime of the TypeScript printer: `Array[T, n]`, a list whose size its type says.

import { stop } from "./failure.ts";
import type { Int } from "./int.ts";

function place(xs: readonly unknown[], i: Int): number {
  return i >= 0n && i < BigInt(xs.length) ? Number(i) : stop("E-CLAIM", `${i} is no index of an array of ${xs.length}`);
}

/** `xs[i]`: outside the array the check stops. */
export function item<T>(xs: readonly T[], i: Int): T {
  return xs[place(xs, i)] as T;
}

/** `xs[i] = v`. */
export function setItem<T>(xs: readonly T[], i: Int, v: T): readonly T[] {
  return xs.with(place(xs, i), v);
}

/** The array with what `change` makes of the item at `i`. */
export function changeItem<T>(xs: readonly T[], i: Int, change: (x: T) => T): readonly T[] {
  const n = place(xs, i);
  return xs.with(n, change(xs[n] as T));
}

/** `n` times the value. */
export function fill<T>(value: T, n: number): readonly T[] {
  return Array.from({ length: n }, () => value);
}
