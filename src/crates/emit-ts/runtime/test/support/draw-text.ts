// Draws of texts by their size: `Text[1..=200]`.

import * as rt from "../../src/runtime/index.ts";
import type { Drawing } from "./seen.ts";

type Sized = rt.SizedType<string>;

/** The most characters of one drawn, unless the least is more. */
const LONGEST = 1000;

export const texts: Drawing<"ints"> = {
  kind: "ints",
  draws: (type) => type instanceof rt.SizedType && type.of === rt.text,
  number: () => undefined,
  base: (type) => (type as Sized).of,
  /** A text with the least or the most characters now and then, else with its own number or the end closest to that. It is cut, or goes on with a word over and over. */
  fresh(type, draw) {
    const { of, least, most } = type as Sized;
    const points = [...(draw.value(of) as string)];
    const last = Math.min(most, Math.max(least, LONGEST));
    const way = draw.rng.below(8);
    const n = way === 0 ? least : way === 1 ? last : Math.min(Math.max(points.length, least), last);
    if (n <= points.length) return points.slice(0, n).join("");
    const more = n - points.length;
    return points.join("") + draw.word().repeat(more).slice(0, more);
  },
};
