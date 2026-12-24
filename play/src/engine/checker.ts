// Checks a program as `spec-lang test` does, in the order that tells the author most the soonest: errors, then tables,
// tests and properties, then every law on a few traces, then every law that held on as many as the command line tries,
// then what mends the red ones.

import { Breaks } from "./breaks.ts";
import { type Maybe, type Pool, type Program, Stopped } from "./pool.ts";
import type { Break, Fix, Opened, Ran, Replay, Source, Unit } from "./protocol.ts";
import type { Ask } from "./worker.ts";

/** Traces of the first pass over the laws. A law that breaks mostly breaks within a few. */
export const FIRST_TRACES = 8;

export type Listener = {
  opened(opened: Opened): void;
  /** `final`: false while a law has held only on the first pass. */
  judged(unit: number, ran: Ran, final: boolean): void;
  /** Every check is known. What comes after it is an offer. */
  finished(): void;
  /** Edits that mend a red unit, when there are any. */
  mended(unit: number, mends: Fix[]): void;
  stopped(message: string): void;
};

export const isRed = (ran: Ran): boolean => ran.checks.some((c) => c.status !== "pass");

export class Checker {
  #pool: Pool;
  #program: Program = { number: 0, files: [] };

  constructor(pool: Pool) {
    this.#pool = pool;
  }

  /** Check a program. What is still running for the one before it is dropped, and its listener hears nothing more. */
  async check(files: Source[], listener: Listener): Promise<void> {
    this.#pool.cancel();
    const program = { number: this.#program.number + 1, files };
    this.#program = program;
    try {
      const opened = await this.#ask<Opened>(program, { do: "open" });
      if (!opened) return;
      listener.opened(opened);
      const red: number[] = [];
      const judge = async (unit: Unit, i: number) => {
        const ran = await (unit.kind === "law" ? this.#law(program, i, listener) : this.#once(program, i, listener));
        if (ran && isRed(ran)) red.push(i);
      };
      const inOrder = [...opened.units.entries()].sort(([, a], [, b]) => Number(a.kind === "law") - Number(b.kind === "law"));
      await Promise.all(inOrder.map(([i, unit]) => judge(unit, i)));
      if (this.#program !== program) return;
      listener.finished();
      red.sort((a, b) => a - b);
      await this.#mend(program, red, listener);
    } catch (error) {
      if (!(error instanceof Stopped)) throw error;
      if (this.#program === program) listener.stopped(error.message);
    }
  }

  /** Step through a test of the program last checked. */
  replay(unit: number): Promise<Maybe<Replay | null>> {
    return this.#pool.askFirst(this.#program, { do: "replay", unit });
  }

  /** The small wrong edits to the program last checked. */
  async breaks(): Promise<Maybe<Breaks>> {
    const program = this.#program;
    const edits = await this.#pool.askFirst<Break[]>(program, { do: "breaks" });
    return edits && new Breaks(edits, (edit) => this.#pool.askFirst(program, { do: "try", edit }));
  }

  /** A question that belongs to a check: once a newer program came it is dropped before it is asked. */
  async #ask<T>(program: Program, ask: Ask): Promise<Maybe<T>> {
    return this.#program === program ? this.#pool.ask<T>(program, ask) : undefined;
  }

  async #once(program: Program, unit: number, listener: Listener): Promise<Maybe<Ran>> {
    const ran = await this.#ask<Ran>(program, { do: "run", unit, traces: 0 });
    if (ran) listener.judged(unit, ran, true);
    return ran;
  }

  async #law(program: Program, unit: number, listener: Listener): Promise<Maybe<Ran>> {
    const first = await this.#ask<Ran>(program, { do: "run", unit, traces: FIRST_TRACES });
    if (!first) return first;
    listener.judged(unit, first, isRed(first));
    return isRed(first) ? first : this.#once(program, unit, listener);
  }

  /**
   * What mends the red units. A search tries many edits, so it comes when the workers are free and nobody waits, one at
   * a time, and the next `check` ends it.
   */
  async #mend(program: Program, red: number[], listener: Listener): Promise<void> {
    for (const unit of red) {
      try {
        const mends = await this.#ask<Fix[]>(program, { do: "mends", unit });
        if (!mends) return;
        if (mends.length > 0) listener.mended(unit, mends);
      } catch (error) {
        // What the checks said still stands: only the offer for this one is missing.
        if (!(error instanceof Stopped)) throw error;
      }
    }
  }
}
