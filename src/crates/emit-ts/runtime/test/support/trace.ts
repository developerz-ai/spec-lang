// A trace of a program in which something waits or falls due: from its start, one choice after another among calls,
// what is ready, time, deliveries that come once more, and a crash.

import * as rt from "../../src/runtime/index.ts";
import type { Runner, Traced } from "./checks.ts";
import type { End } from "./ends.ts";
import { randomEvent } from "./laws.ts";
import type { Side } from "./pair.ts";
import type { Rng } from "./rng.ts";
import { TestEngine, type World } from "./world.ts";

/** How much of what waits runs after each call that leads to a start. */
const SETTLED = 100;

/** How much falls due in one advance: a program with a second and a week in it would have traces without an end. */
const FALLEN = 100;

type Kind = "call" | "ready" | "advance" | "again" | "crash";

/** The world of a trace: it keeps what happened, and draws every order. */
export class TraceEngine<W extends World<W>, V> extends TestEngine<W> implements Side<W, V> {
  protected override readonly most = FALLEN;
  steps: rt.Step<V>[] = [];
  /** The world it began in. */
  start: V;
  /** Deliveries that may come once more. */
  again: rt.Queued[] = [];
  /** Which timers fire. */
  fires: readonly rt.RuleInfo<W>[] = [];
  /** Whether calls to the outside go wrong, and whether a crash may cut one off. */
  lossy: { readonly crash: boolean } | undefined;

  constructor(
    readonly r: Runner<W, V>,
    w: W,
    kernel: rt.Kernel<W>,
    private last: V,
  ) {
    super(w, kernel);
    this.start = last;
  }

  /** What came before is no part of the trace. */
  begins(): void {
    this.steps = [];
    this.again = [];
    this.last = this.r.program.value(this.w);
    this.start = this.last;
  }

  calls({ rule, args }: rt.Event): void {
    this.callOrBegin(rule as unknown as rt.RuleInfo<W>, args);
  }

  chance(seed: bigint, ids: bigint): void {
    this.count("words", () => seed);
    this.count("ids", () => ids);
  }

  made(): bigint {
    return this.kernel.counters.get(this.w).ids;
  }

  protected override happened(event: rt.Event, reply: rt.Attempt<unknown>): void {
    const [before, after] = [this.last, this.r.program.value(this.w)];
    const rule = event.rule as unknown as rt.RuleInfo<W>;
    this.steps.push({ event, reply: rt.replied(rule, reply), before, after, at: this.now() });
    this.last = after;
  }

  protected override taken(item: rt.Queued): void {
    const to = this.kernel.waits[item.item.kind];
    if (to === undefined || !to.event) return;
    const inLane = (q: rt.Queued) => q.commit === item.commit && this.kernel.waits[q.item.kind]?.rule === to.rule;
    this.again = [...this.again.filter((q) => !inLane(q)), item];
  }

  protected override answer(canFail: boolean): rt.Answer {
    if (this.lossy === undefined) return super.answer(canFail);
    const drawn = this.pick(8);
    if (canFail && drawn === 5) return "loses the reply";
    if (canFail && drawn === 6) return "loses the request";
    return this.lossy.crash && drawn === 7 ? "crashes" : "replies";
  }

  protected override newSteps(): number {
    return 1;
  }

  protected override due(): readonly rt.Due[] {
    return super.due().filter((d) => {
      const fall = this.kernel.falls[d.what.kind];
      return fall?.kind !== "timer" || this.fires.includes(fall.rule);
    });
  }

  /** A trace has every story: one of those that are due at the same time. */
  protected override first(due: readonly rt.Due[]): void {
    const tied = due.filter((d) => d.at === due[0]?.at);
    this.fall(tied[this.pick(tied.length)] as rt.Due);
  }

  /** The rule of a timer is no step when it changed nothing, refused nothing and made nothing run. */
  protected override fire(rule: rt.RuleInfo<W>): void {
    const [steps, before, ready] = [this.steps.length, this.last, this.waiting()];
    super.fire(rule);
    const step = this.steps[steps];
    if (step?.reply.kind === "Ok" && this.isSame(before, step.after) && ready === this.waiting()) this.steps.pop();
  }

  private waiting(): number {
    return this.kernel.ready(this.w).length;
  }

  private isSame(a: V, b: V): boolean {
    const of = (v: V, prop: string) => (v as Record<string, unknown>)[prop];
    return this.r.program.states.every((s) => s.type.compare(of(a, s.prop), of(b, s.prop)) === 0);
  }

  /** What waits, at most `SETTLED` of it. */
  settleSome(): void {
    for (let i = 0; i < SETTLED; i++) {
      const ready = this.kernel.ready(this.w);
      if (ready.length === 0) return;
      this.perform(ready[this.pick(ready.length)] as rt.Tagged);
    }
  }

  /** One choice; false when nothing can happen. */
  next(rng: Rng, law: rt.LawInfo<W>): boolean {
    const ready = this.kernel.ready(this.w);
    const { timed, crash } = law.waits ?? { timed: false, crash: false };
    const weighed: readonly (readonly [Kind, number, boolean])[] = [
      ["call", 4, law.traced.length > 0],
      ["ready", 4, ready.length > 0],
      ["advance", 2, timed],
      ["again", 1, this.again.length > 0],
      ["crash", 1, crash],
    ];
    switch (choice(rng, weighed)) {
      case undefined:
        return false;
      case "call": {
        const { rule, args } = randomEvent(this.r, this.w, rng, law, law.traced);
        this.callOrBegin(rule as unknown as rt.RuleInfo<W>, args);
        break;
      }
      case "ready":
        this.perform(ready[this.pick(ready.length)] as rt.Tagged);
        break;
      case "advance":
        this.passTime(rng);
        break;
      case "again":
        this.deliver(this.again.splice(this.pick(this.again.length), 1)[0] as rt.Queued);
        break;
      case "crash":
        this.happened(
          { rule: this.kernel.crash as unknown as rt.RuleInfo<never>, args: [] },
          { kind: "Ok", value: null },
        );
        break;
    }
    return true;
  }

  /** Time passes: to one thing that is due, which nothing settles after, or by a length. */
  private passTime(rng: Rng): void {
    const due = this.due();
    if (due.length > 0 && rng.below(2) === 0) this.first(due);
    else this.advance(length(rng, this.kernel.durations));
  }
}

/** One of what is possible, by weight. Nothing is drawn where only a call is. */
function choice(rng: Rng, weighed: readonly (readonly [Kind, number, boolean])[]): Kind | undefined {
  const possible = weighed.filter(([, , is]) => is);
  if (possible.every(([kind]) => kind === "call")) return possible[0]?.[0];
  let at = rng.below(possible.reduce((sum, [, weight]) => sum + weight, 0));
  return possible.find(([, weight]) => {
    at -= weight;
    return at < 0;
  })?.[0];
}

/** At least 1 ns, near a length that the program names: that, one more, one less, or any up to twice the longest. */
function length(rng: Rng, named: readonly bigint[]): bigint {
  const how = rng.below(4);
  const longest = named.reduce((a, b) => (a > b ? a : b), 0n);
  const drawn = how === 3 ? rng.between(0n, 2n * longest) : (rng.pick(named) ?? 0n) + ([0n, 1n, -1n][how] ?? 0n);
  return drawn > 1n ? drawn : 1n;
}

/** Where a trace of a law starts: in `start`, or where random calls of its start rules lead. */
export function begun<W extends World<W>, V>(
  kernel: rt.Kernel<W>,
  r: Runner<W, V>,
  rng: Rng,
  law: rt.LawInfo<W>,
  seed: bigint,
  start: V | undefined,
): TraceEngine<W, V> {
  const w = r.fresh();
  const engine = new TraceEngine(r, w, kernel, r.program.value(w));
  w.engine = engine;
  engine.order = rng;
  engine.from(seed);
  if (start !== undefined) {
    r.enter(w, start);
    for (const { settle } of kernel.placed) settle(w, 0n);
  } else {
    const calls = rng.below(r.config.prefix + 1);
    for (let i = 0; i < calls && law.start.length > 0; i++) {
      const { rule, args } = randomEvent(r, w, rng, law, law.start);
      engine.callOrBegin(rule as unknown as rt.RuleInfo<W>, args);
      engine.settleSome();
    }
    kernel.forget(w);
  }
  engine.fires = law.waits?.fires ?? [];
  engine.lossy = { crash: law.waits?.crash ?? false };
  engine.begins();
  return engine;
}

/** A trace of a law from there. */
export function traceOf<W extends World<W>, V>(
  kernel: rt.Kernel<W>,
  r: Runner<W, V>,
  rng: Rng,
  law: rt.LawInfo<W>,
  seed: bigint,
  start: V | undefined,
): Traced<V> {
  const engine = begun(kernel, r, rng, law, seed, start);
  let stopped: End | undefined;
  try {
    for (let i = 0; i < r.config.steps && engine.next(rng, law); i++);
  } catch (end) {
    stopped = { end };
  }
  const { steps } = engine;
  return { trace: { steps, states: [engine.start, ...steps.map((s) => s.after)] }, stopped };
}
