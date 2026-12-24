// The spec-lang runtime of the TypeScript printer: `re"..."` as the compiler made it, a table that reads a text once.

import { Type } from "./types.ts";

export class Pattern {
  constructor(
    /** Its place among the program's patterns, which ascend by their text. */
    readonly index: number,
    /** As written between the quotes. */
    readonly text: string,
    /** First and last code point and class of each range, ascending: a character outside of them is in no match. */
    readonly classes: readonly (readonly [number, number, number])[],
    /** The next state, by state, by class. It starts in state 0. */
    readonly next: readonly (readonly number[])[],
    /** The states a text may end in. */
    readonly ends: readonly number[],
  ) {}
}

/** Whether the whole of `text` is one of the pattern's. */
export function matches(text: string, pattern: Pattern): boolean {
  let state = 0;
  for (const char of text) {
    const next = pattern.next[state]?.[classOf(pattern, char.codePointAt(0) ?? 0)];
    if (next === undefined) return false;
    state = next;
  }
  return pattern.ends.includes(state);
}

/** The class of a code point, -1 for one in no range. */
export function classOf(pattern: Pattern, point: number): number {
  let [lo, hi] = [0, pattern.classes.length];
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    const [first, last, found] = pattern.classes[mid] as readonly [number, number, number];
    if (point < first) hi = mid;
    else if (point > last) lo = mid + 1;
    else return found;
  }
  return -1;
}

export class PatternType extends Type<Pattern> {
  readonly key = "Regex";
  compare(a: Pattern, b: Pattern): number {
    return a.index - b.index;
  }
  show(v: Pattern): string {
    return `re"${v.text}"`;
  }
}

export const pattern = new PatternType();
