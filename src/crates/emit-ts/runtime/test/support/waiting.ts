// What the runner of the checks does with a program in which something waits or falls due.

import type * as rt from "../../src/runtime/index.ts";
import type { Waiting as Hooks, Runner, Traced } from "./checks.ts";
import type { Start } from "./laws.ts";
import { Rng, seedFor } from "./rng.ts";
import { traceOf } from "./trace.ts";
import { engine, TestEngine, type World } from "./world.ts";

export class Waiting<W extends World<W>, V> implements Hooks<W, V> {
  constructor(readonly kernel: rt.Kernel<W>) {}

  /** The world, with an engine that a test commands. */
  static world<W extends World<W>>(w: W, kernel: rt.Kernel<W>): W {
    w.engine = new TestEngine(w, kernel);
    return w;
  }

  begin(w: W, base: bigint, run: string, goesOn: boolean): void {
    const test = engine(w);
    if (!goesOn) test.from(seedFor(base, `${run}#world`, 0));
    test.order = new Rng(seedFor(base, `${run}#order`, 0));
  }

  takeOver(w: W, end: W): boolean {
    return engine(w).takeOver(engine(end));
  }

  placed(w: W, state: string): void {
    this.kernel.placed.find((p) => p.state === state)?.settle(w, w.engine.now());
  }

  underWay(w: W): readonly rt.RuleInfo<W>[] {
    const tasks = Object.values(this.kernel.tasks);
    const lives = (t: rt.TaskRuns<W>) =>
      t
        .runs(w)
        .values()
        .some((run) => run.end.kind === "Live");
    return tasks.filter(lives).map((t) => t.task);
  }

  trace(r: Runner<W, V>, rng: Rng, law: rt.LawInfo<W>, index: number, start: Start<W, V>): Traced<V> {
    const seed = seedFor(r.config.seed, `${law.id}#world`, index);
    return traceOf(this.kernel, r, rng, law, index, seed, start);
  }
}
