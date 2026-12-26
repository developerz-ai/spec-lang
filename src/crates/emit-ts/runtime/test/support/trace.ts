// A trace of a program in which something waits or falls due: from its start, one choice after another among calls,
// what is ready, time, deliveries that come once more, and a crash.

import * as rt from "../../src/runtime/index.ts";
import type { Runner, Traced } from "./checks.ts";
import { Close } from "./close.ts";
import type { End } from "./ends.ts";
import { callable, LONG, made, randomEvent, type Start, stepsOf } from "./laws.ts";
import type { Next, Side } from "./pair.ts";
import type { Rng } from "./rng.ts";
import { TestEngine, type World } from "./world.ts";

/** How much of what waits runs after each call that leads to a start. */
const SETTLED = 100;

/** How much falls due in one advance: a program with a second and a week in it would have traces without an end. */
const FALLEN = 100;

/** How many things may fall due after a trace, and how much may run after each of them, before nobody looks any longer. */
const WATCHED = 1000;
/** The same where the law says for how long it asks: that may be an hour of a timer that rings every second. */
const WATCHED_FOR_A_TIME = 10_000;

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
    private last: V = r.program.value(w),
  ) {
    super(w, kernel);
    this.start = this.last;
  }

  /** What came before is no part of the trace. */
  private begins(): void {
    this.steps = [];
    this.again = [];
    this.last = rt.reached(this.r.program.value(this.w), this.now());
    this.start = this.last;
  }

  /** From here on what happens is a step of a trace of `law`, and the outside may fail. */
  watches(law: rt.LawInfo<W>): void {
    this.fires = law.waits?.fires ?? [];
    this.lossy = { crash: law.waits?.crash ?? false };
    this.begins();
  }

  /** A drawn call from outside; false when nobody makes it. */
  calls(event: rt.Event): boolean {
    if (this.r.program.owners?.areOwned(event, this.last as object) === false) return false;
    const call = () => {
      this.callOrBegin(event.rule as unknown as rt.RuleInfo<W>, event.args);
      return true;
    };
    return made(event, call) ?? false;
  }

  chance(seed: bigint, ids: bigint): void {
    this.count("words", () => seed);
    this.count("ids", () => ids);
  }

  made(): bigint {
    return this.kernel.counters.get(this.w).ids;
  }

  protected override happened(event: rt.Event, reply: rt.Attempt<unknown>): void {
    const [before, after] = [this.last, rt.reached(this.r.program.value(this.w), this.now())];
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
    const asked = this.askedFor(canFail);
    if (asked !== undefined) return asked;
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
    const tied = atOnce(due);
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

  /** What happens next, in a `close` trace or in any other; nothing when nothing can. */
  drawn(rng: Rng, law: rt.LawInfo<W>, close?: Close<W>): Next | undefined {
    const ready = this.waiting();
    const rules = close?.rules ?? law.traced;
    const { timed, crash, prompt } = law.waits ?? { timed: false, crash: false };
    const weighed: readonly (readonly [Kind, number, boolean])[] = [
      ["call", 4, callable(this.r, this.w, rules).length > 0],
      ["ready", 4, ready > 0],
      ["advance", 2, timed && !(prompt && ready > 0)],
      ["again", 1, this.again.length > 0],
      ["crash", 1, crash],
    ];
    switch (choice(rng, weighed)) {
      case undefined:
        return undefined;
      case "call":
        return { kind: "call", event: randomEvent(this.r, this.w, rng, law, rules, close) as rt.Event };
      case "ready":
        return { kind: "ready", at: oneOf(rng, ready) };
      case "again":
        return { kind: "again", at: oneOf(rng, this.again.length) };
      case "crash":
        return { kind: "crash" };
      case "advance": {
        const near = close !== undefined && rng.chance(3, 4) ? this.moment(rng) : undefined;
        if (near !== undefined) return near;
        const due = atOnce(this.due()).length;
        if (due > 0 && rng.below(2) === 0) return { kind: "due", at: oneOf(rng, due) };
        return { kind: "advance", by: length(rng, this.kernel.durations) };
      }
    }
  }

  /**
   * Time goes to the next moment, just before it or just after it: one at which something is due, or one that the world
   * keeps, or a length of the program after it. Nothing where none is to come.
   */
  private moment(rng: Rng): Next | undefined {
    const [now, falls] = [this.now(), atOnce(this.due())];
    const seen = this.r.seen(this.r.places(this.r.program.value(this.w)));
    const kept = seen.from(0).numbersOf("times");
    const edges = kept.flatMap((t) => this.kernel.durations.map((d) => t + d)).filter((t) => t > now);
    const edge = edges.reduce<bigint | undefined>((a, b) => (a !== undefined && a < b ? a : b), undefined);
    const due = falls[0] && (falls[0].at > now ? falls[0].at : now);
    const next = due !== undefined && (edge === undefined || rng.chance(1, 2)) ? due : edge;
    if (next === undefined) return undefined;
    const by = next - now;
    const way = rng.below(4);
    if (way === 0) return next === due ? { kind: "due", at: oneOf(rng, falls.length) } : { kind: "advance", by };
    if (way === 1) return { kind: "advance", by: by > 1n ? by - 1n : 1n };
    return { kind: "advance", by: by + 1n };
  }

  does(next: Next, order: Rng): boolean {
    this.order = order;
    switch (next.kind) {
      case "call":
        return this.calls(next.event);
      case "ready":
        return one(this.kernel.ready(this.w)[next.at], (turn) => this.perform(turn));
      case "again":
        return one(this.again.splice(next.at, 1)[0], (item) => this.deliver(item));
      case "due":
        return one(atOnce(this.due())[next.at], (due) => this.fall(due));
      case "advance":
        this.advance(next.by);
        return true;
      case "crash":
        this.happened(
          { rule: this.kernel.crash as unknown as rt.RuleInfo<never>, args: [] },
          { kind: "Ok", value: null },
        );
        return true;
    }
  }

  /**
   * What comes after the last step, when nobody calls any more and nothing goes wrong: nothing is drawn for it. No
   * question goes beyond `horizon` from now, when there is one.
   */
  watch(horizon: bigint | undefined): rt.Tail<V> {
    this.order = undefined;
    this.lossy = undefined;
    const until = horizon === undefined ? undefined : this.now() + horizon;
    const steps = this.steps;
    this.steps = [];
    const states: V[] = [];
    // The timers that rang since something changed, and changed nothing.
    const idle = new Set<string>();
    const isIdle = ({ what }: rt.Due) => {
      const fall = this.kernel.falls[what.kind];
      return fall?.kind === "timer" && fall.timeless && idle.has(what.kind);
    };
    /** The states that came to be now; whether one of them is another than the one before it. */
    const changed = () => {
      const now = this.steps.splice(0);
      states.push(...now.map((s) => s.after));
      return now.some((s) => !this.isSame(s.before, s.after));
    };
    let [rest, end] = [false, 0n];
    for (let i = 0; i < (horizon === undefined ? WATCHED : WATCHED_FOR_A_TIME); i++) {
      for (let k = 0; k < WATCHED && this.waiting() > 0; k++) this.perform(this.kernel.ready(this.w)[0] as rt.Tagged);
      if (changed()) idle.clear();
      if (this.waiting() > 0) break;
      const due = this.due();
      const next = due[0];
      rest = next === undefined || due.every(isIdle);
      if (rest || next === undefined) break;
      end = next.at;
      if (until !== undefined && end > until) break;
      this.fall(next);
      const isTimer = this.kernel.falls[next.what.kind]?.kind === "timer";
      if (!changed() && isTimer && this.waiting() === 0) idle.add(next.what.kind);
      else idle.clear();
    }
    this.steps = steps;
    return { states, rest, end };
  }
}

/** Those that are due next, at one time. */
const atOnce = (due: readonly rt.Due[]): readonly rt.Due[] => due.filter((d) => d.at === due[0]?.at);

/** One of `0..n`; nothing is drawn of one. */
const oneOf = (rng: Rng, n: number): number => (n > 1 ? rng.below(n) : 0);

/** `act` with what is there; false when nothing is. */
function one<T>(of: T | undefined, act: (of: T) => void): boolean {
  if (of === undefined) return false;
  act(of);
  return true;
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

/** Where a trace of a law starts. */
export function begun<W extends World<W>, V>(
  kernel: rt.Kernel<W>,
  r: Runner<W, V>,
  rng: Rng,
  law: rt.LawInfo<W>,
  seed: bigint,
  start: Start<W, V>,
): TraceEngine<W, V> {
  return begin(new TraceEngine(r, start.from === "given" ? start.begin() : r.fresh(), kernel), rng, law, seed, start);
}

/** Leads `engine`, which stands in a new world, to where a trace starts. */
export function begin<W extends World<W>, V, E extends TraceEngine<W, V>>(
  engine: E,
  rng: Rng,
  law: rt.LawInfo<W>,
  seed: bigint,
  start: Start<W, V>,
): E {
  const { w, r, kernel } = engine;
  w.engine = engine;
  engine.order = rng;
  engine.from(seed, start.from === "given" && start.seeded);
  if (start.from === "drawn") {
    r.enter(w, start.world);
    for (const { settle } of kernel.placed) settle(w, 0n);
  } else if (start.from === "calls") {
    const calls = rng.below(r.config.prefix + 1);
    for (let i = 0; i < calls; i++) {
      const event = randomEvent(r, w, rng, law, law.start);
      if (event === undefined) break;
      engine.calls(event);
      engine.settleSome();
    }
    kernel.forget(w);
  }
  engine.watches(law);
  return engine;
}

/** A trace of a law from there. */
export function traceOf<W extends World<W>, V>(
  kernel: rt.Kernel<W>,
  r: Runner<W, V>,
  rng: Rng,
  law: rt.LawInfo<W>,
  index: number,
  seed: bigint,
  start: Start<W, V>,
): Traced<V> {
  const engine = begun(kernel, r, rng, law, seed, start);
  return ended(engine, law, () => {
    const most = stepsOf(r, rng, law);
    const close = Close.draw(rng, law, index);
    for (let i = most; i > 0 && engine.steps.length < LONG; i--) {
      const next = engine.drawn(rng, law, close);
      if (next === undefined) break;
      engine.does(next, rng);
    }
  });
}

/** The trace that `run` makes, and what comes after it where the law asks for that. */
export function ended<W extends World<W>, V>(
  engine: TraceEngine<W, V>,
  law: rt.LawInfo<W>,
  run: () => void,
): Traced<V> {
  let stopped: End | undefined;
  let tail: rt.Tail<V> | undefined;
  try {
    run();
    tail = law.ahead && engine.watch(law.ahead.horizon);
  } catch (end) {
    stopped = { end };
  }
  const { steps } = engine;
  const trace = { steps, states: [engine.start, ...steps.map((s) => s.after)], ...(tail && { tail }) };
  return { trace, stopped };
}
