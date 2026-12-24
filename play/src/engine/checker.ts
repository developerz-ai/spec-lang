// Checks a program as `spec-lang test` does, in the order that tells the author most the soonest: errors, then tables,
// tests and properties, then every law on a few traces, then every law that held on as many as the command line tries.

import { type Maybe, type Pool, type Program, Stopped } from "./pool.ts";
import type { Break, Fix, Opened, Ran, Replay, Source, Unit } from "./protocol.ts";

/** Traces of the first pass over the laws. A law that breaks mostly breaks within a few. */
export const FIRST_TRACES = 8;

export type Listener = {
  opened(opened: Opened): void;
  /** `final`: false while a law has held only on the first pass. */
  judged(unit: number, ran: Ran, final: boolean): void;
  finished(): void;
  stopped(message: string): void;
};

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
      const opened = await this.#pool.ask<Opened>(program, { do: "open" });
      if (!opened) return;
      listener.opened(opened);
      const judge = (unit: Unit, i: number) => (unit.kind === "law" ? this.#law(program, i, listener) : this.#once(program, i, listener));
      const inOrder = [...opened.units.entries()].sort(([, a], [, b]) => Number(a.kind === "law") - Number(b.kind === "law"));
      await Promise.all(inOrder.map(([i, unit]) => judge(unit, i)));
      if (this.#program === program) listener.finished();
    } catch (error) {
      if (!(error instanceof Stopped)) throw error;
      if (this.#program === program) listener.stopped(error.message);
    }
  }

  /** Step through a test of the program last checked. */
  replay(unit: number): Promise<Maybe<Replay | null>> {
    return this.#pool.ask(this.#program, { do: "replay", unit });
  }

  /** What mends the red check of a unit of the program last checked. */
  mends(unit: number): Promise<Maybe<Fix[]>> {
    return this.#pool.ask(this.#program, { do: "mends", unit });
  }

  /** The small wrong edits to the program last checked. */
  breaks(): Promise<Maybe<Break[]>> {
    return this.#pool.ask(this.#program, { do: "breaks" });
  }

  async #once(program: Program, unit: number, listener: Listener): Promise<void> {
    const ran = await this.#pool.ask<Ran>(program, { do: "run", unit, traces: 0 });
    if (ran) listener.judged(unit, ran, true);
  }

  async #law(program: Program, unit: number, listener: Listener): Promise<void> {
    const first = await this.#pool.ask<Ran>(program, { do: "run", unit, traces: FIRST_TRACES });
    if (!first) return;
    const held = first.checks.every((c) => c.status === "pass");
    listener.judged(unit, first, !held);
    if (!held) return;
    const all = await this.#pool.ask<Ran>(program, { do: "run", unit, traces: 0 });
    if (all) listener.judged(unit, all, true);
  }
}
