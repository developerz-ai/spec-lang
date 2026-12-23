// The printed program as the page holds it. Every question goes to a rule or a function of src/, every answer is theirs.

import type { Side } from "../gen/bun/src/chess/board.ts";
import { claimable } from "../gen/bun/src/chess/ending.ts";
import { pieceLetter, squareName, write } from "../gen/bun/src/chess/fen.ts";
import { choices, line, type Ply, verdict } from "../gen/bun/src/chess/game.ts";
import { legal, type Move } from "../gen/bun/src/chess/moves.ts";
import { bySquares, said } from "../gen/bun/src/chess/notation.ts";
import { sentence } from "../gen/bun/src/chess/render.ts";
import * as rules from "../gen/bun/src/chess/table.ts";
import { type OutHandler, World } from "../gen/bun/src/machine.ts";
import { Failure } from "../gen/bun/src/runtime/index.ts";

/** A move that may be played now: its squares by name, and the officer it makes of a pawn. */
export interface Choice {
  readonly from: string;
  readonly to: string;
  readonly officer: string | null;
  readonly text: string;
}

/** What there is to see. */
export interface View {
  /** The letter of a FEN for every man, by the name of its square. */
  readonly men: ReadonlyMap<string, string>;
  readonly turn: Side["kind"];
  readonly choices: readonly Choice[];
  readonly last: readonly string[];
  readonly over: boolean;
  readonly claimable: boolean;
  readonly sentence: string;
  /** Who moved, the number of the move, and the move as players write it. */
  readonly score: readonly { readonly side: Side["kind"]; readonly number: string; readonly said: string }[];
  readonly text: string;
}

/** The commands print the board for a terminal. A page draws it, so what they print goes nowhere. */
const unheard: OutHandler = { line: () => null, text: () => "", save: () => null, restore: () => {} };

export class Table {
  private readonly world = new World({ out: unheard });
  private readonly written = new WeakMap<Ply, string>();

  start(from?: string): string | null {
    return this.ask(() => rules.new_(this.world, from));
  }

  play(move: string): string | null {
    return this.ask(() => rules.play(this.world, move));
  }

  back(): string | null {
    return this.ask(() => rules.back(this.world));
  }

  claim(): string | null {
    return this.ask(() => rules.claim(this.world));
  }

  view(): View {
    const w = this.world;
    const now = verdict(w);
    const last = w.past.at(-1)?.move;
    return {
      men: new Map(w.current.board.keys().map((s) => [squareName(s), pieceLetter(w.current.board.at(s))])),
      turn: w.current.turn.kind,
      choices: choices(w).map(choice),
      last: last ? [squareName(last.from), squareName(last.to)] : [],
      over: now.kind !== "Open",
      claimable: now.kind === "Open" && claimable(line(w)).kind === "Some",
      sentence: sentence(w.current, now),
      score: w.past.map((ply) => ({
        side: ply.before.turn.kind,
        number: `${ply.before.round}`,
        said: this.said(ply),
      })),
      text: write(w.current),
    };
  }

  private said(ply: Ply): string {
    const known = this.written.get(ply) ?? said(ply.before, legal(ply.before), ply.move);
    this.written.set(ply, known);
    return known;
  }

  /** The name of the refusal, or null when the rule went through. */
  private ask(rule: () => unknown): string | null {
    try {
      rule();
      return null;
    } catch (e) {
      if (e instanceof Failure) return e.failure;
      throw e;
    }
  }
}

function choice(m: Move): Choice {
  const text = bySquares(m);
  return { from: text.slice(0, 2), to: text.slice(2, 4), officer: text.slice(4) || null, text };
}
