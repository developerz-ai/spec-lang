// The spec-lang runtime of the TypeScript printer: `@memo`, the last results of a function that reads nothing.

import type { Type } from "./types.ts";

/** Keeps at most `size` results by their arguments, whose type `type` gives; the oldest leaves first. */
export function memo<A, T>(size: number, type: () => Type<A>): (args: A, compute: () => T) => T {
  const kept = new Map<string, T>();
  return (args, compute) => {
    // Two values of a type read alike only when they are equal.
    const key = type().show(args);
    const known = kept.get(key);
    if (known !== undefined) return known;
    const value = compute();
    kept.set(key, value);
    for (const oldest of kept.keys()) {
      if (kept.size <= size) break;
      kept.delete(oldest);
    }
    return value;
  };
}
