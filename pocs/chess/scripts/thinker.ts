// The opponent on a thread of its own, so the page stays awake: a position as text comes in, the move's squares go out.

import { read } from "../gen/bun/src/chess/fen.ts";
import { bySquares } from "../gen/bun/src/chess/notation.ts";
import { best } from "../gen/bun/src/chess/search.ts";

export interface Question {
  readonly position: string;
  readonly depth: bigint;
}

declare const self: Worker;

self.onmessage = ({ data }: MessageEvent<Question>) => {
  const move = best(read(data.position), data.depth);
  self.postMessage(move.kind === "Some" ? bySquares(move.value) : null);
};
