// Draws of texts that a pattern leaves: a walk along its table that takes only what can still end, so no draw is thrown
// away.

import * as rt from "../../src/runtime/index.ts";
import { MIX } from "./generate.ts";
import type { Rng } from "./rng.ts";
import type { Drawing } from "./seen.ts";

/** What the patterns and the size of a type leave of all texts. */
interface Texts {
  readonly table: rt.Pattern;
  /** The size of the shortest. */
  readonly least: number;
  /** No text has a greater size; without it there is always a longer one. */
  readonly most?: number;
}

/** The most characters of one drawn, unless the shortest has more. */
const LONGEST = 1000;

const PLAIN = Array.from({ length: 95 }, (_, i) => String.fromCharCode(32 + i));

/** Draws the types that claim a pattern, by the numbers of their claims. */
export function patterned(claims: Readonly<Record<number, Texts>>): Drawing<"ints"> {
  const walks = new Map(Object.entries(claims).map(([claim, texts]) => [Number(claim), new Walk(texts)]));
  const walkOf = (type: rt.Type) => (type instanceof rt.WhereType ? walks.get(type.claim.id) : undefined);
  return {
    kind: "ints",
    draws: (type) => walkOf(type) !== undefined,
    number: () => undefined,
    fresh(type, draw) {
      const walk = walkOf(type) as Walk;
      return draw.knownText((t) => walk.takes(t)) ?? walk.text(draw.rng, (most) => draw.size(most));
    },
  };
}

/** A `Regex` is one of those that the program writes. */
export function among(patterns: readonly rt.Pattern[]): Drawing<"ints"> {
  return {
    kind: "ints",
    draws: (type) => type === rt.pattern,
    isFew: true,
    number: () => undefined,
    fresh: (_, draw) => draw.rng.pick(patterns),
  };
}

/** The characters of a class. */
interface Characters {
  readonly ranges: (readonly [number, number])[];
  readonly plain: string[];
  readonly mix: string[];
}

class Walk {
  private readonly classes: readonly Characters[];
  /** By how many characters are left, whether a text can end after exactly as many, by state. All behind the last row are like it. */
  private readonly ends: (readonly boolean[])[];

  constructor(private readonly texts: Texts) {
    const { classes, next, ends } = texts.table;
    this.classes = (next[0] ?? []).map(() => ({ ranges: [], plain: [], mix: [] }));
    for (const [first, last, of] of classes) this.classes[of]?.ranges.push([first, last]);
    for (const c of PLAIN) this.classOf(c)?.plain.push(c);
    for (const c of MIX) this.classOf(c)?.mix.push(c);
    this.ends = [next.map((_, state) => ends.includes(state))];
  }

  private classOf(c: string): Characters | undefined {
    return this.classes[rt.classOf(this.texts.table, c.codePointAt(0) ?? 0)];
  }

  takes(text: string): boolean {
    const size = [...text].length;
    const { table, least, most = size } = this.texts;
    return least <= size && size <= most && rt.matches(text, table);
  }

  /** The size, then whether the characters are plain ones, then one after the other: a way that can still end, and a character that leads there. */
  text(rng: Rng, drawn: (most: number) => number): string {
    const { table, least, most } = this.texts;
    const top = Math.min(most ?? Number.POSITIVE_INFINITY, Math.max(LONGEST, least));
    const way = rng.below(8);
    let size = least;
    if (way === 1 && most !== undefined) size = top;
    else if (way > 0) {
      const n = drawn(top);
      size = n < least ? Math.min(least + n, top) : n;
    }
    while (size > least && !this.canEnd(size, 0)) size -= 1;
    const plain = rng.chance(1, 2);
    let [state, text] = [0, ""];
    for (let left = size - 1; left >= 0; left--) {
      const row = table.next[state] ?? [];
      const way = rng.pick([...row.keys()].filter((of) => this.canEnd(left, row[of] ?? 0))) ?? 0;
      text += character(rng, this.classes[way] as Characters, plain);
      state = row[way] ?? 0;
    }
    return text;
  }

  /** Whether a text can end after exactly `left` more characters from this state. */
  private canEnd(left: number, state: number): boolean {
    while (this.ends.length <= left) {
      const last = this.ends[this.ends.length - 1] ?? [];
      const row = this.texts.table.next.map((states) => states.some((to) => last[to]));
      if (row.every((ends, i) => ends === last[i])) break;
      this.ends.push(row);
    }
    return this.ends[Math.min(left, this.ends.length - 1)]?.[state] ?? false;
  }
}

function character(rng: Rng, { ranges, plain, mix }: Characters, isPlain: boolean): string {
  const way = isPlain ? 3 : rng.below(4);
  const one = rng.pick(way === 3 ? plain : way === 2 ? mix : []);
  if (one !== undefined) return one;
  const [first, last] = rng.pick(ranges) ?? [0, 0];
  if (way === 0) return String.fromCodePoint(rng.chance(1, 2) ? first : last);
  return String.fromCodePoint(first + rng.below(last - first + 1));
}
