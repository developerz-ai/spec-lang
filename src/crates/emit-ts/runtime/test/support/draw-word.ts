// Draws of machine words: each as the range from its least number to its greatest.

import * as rt from "../../src/runtime/index.ts";
import type { Drawing } from "./seen.ts";

export const words: Drawing<"ints"> = {
  kind: "ints",
  draws: (type) => type instanceof rt.WordType,
  number: (_, v) => v as bigint,
  fresh(type, draw) {
    const { lo, hi } = type as rt.WordType;
    return draw.range({ lo, hi, inclusive: true }, () => draw.near("ints"));
  },
};
