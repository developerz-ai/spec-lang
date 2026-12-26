// The world of a check: time passes when a test says so, chance comes from a seed, and calls go wrong where a test or a
// trace makes them.

import * as rt from "../../src/runtime/index.ts";
import { Rng } from "./rng.ts";

/** How many commits of one call may lose a race. */
const CONFLICTS = 5;

/** How many of the next calls each fault hits. */
interface Faults {
  conflicts: bigint;
  requests: bigint;
  replies: bigint;
  twice: bigint;
}

const WORD = (1n << 64n) - 1n;
const HALF = (1n << 32n) - 1n;

/** A world in which something waits. */
export interface World<W extends rt.Machine> extends rt.Machine {
  engine: rt.Engine<W>;
}

/** What a test tells the world beside its calls. */
export function engine<W extends World<W>>(w: W): TestEngine<W> {
  return w.engine as TestEngine<W>;
}

export class TestEngine<W extends rt.Machine> extends rt.Engine<W> {
  private readonly faults: Faults = { conflicts: 0n, requests: 0n, replies: 0n, twice: 0n };
  /** `random.seed(n)` was called: a new seed of the world changes no draw. */
  private seeded = false;
  /** Where an order is drawn from; without it nothing overtakes. */
  order: Rng | undefined;
  /** How much may fall due in one advance: it ends at the time of the last. */
  protected readonly most: number = Number.POSITIVE_INFINITY;

  /** In a world that a test left, what it asked for is still to come. */
  constructor(w: W, kernel: rt.Kernel<W>) {
    super(w, kernel);
    const { engine: before } = w as { readonly engine?: unknown };
    if (before instanceof TestEngine) Object.assign(this.faults, before.faults);
  }

  /** What was still to go wrong where another run ended is to come here too; false where something is already. */
  takeOver(end: TestEngine<W>): boolean {
    const none = Object.values(end.faults).every((n) => n === 0n);
    if (none || rt.equal(this.faults, end.faults)) return true;
    if (Object.values(this.faults).some((n) => n > 0n)) return false;
    Object.assign(this.faults, end.faults);
    return true;
  }

  protected pick(n: number): number {
    return n > 1 ? (this.order?.below(n) ?? 0) : 0;
  }

  // ---- calls ----

  /** A call by a test: a commit, and then everything that it causes. */
  call<T>(call: () => T): T {
    const reply = rt.tryCall(() => this.commit(call));
    this.settle();
    return rt.unwrap(reply);
  }

  /** A call of a task by a test: one attempt, and then everything that it causes. */
  direct<T>(turn: string, args: readonly unknown[]): T {
    const reply = rt.tryCall(() => this.attempt(this.kernel.tasks[turn] as rt.TaskRuns<W>, args) as T);
    this.settle();
    return rt.unwrap(reply);
  }

  /** Loses a race where one is still to come: what the call did is undone, and it runs again. */
  override commit<T>(call: () => T): T {
    for (let lost = 1; this.faults.conflicts > 0n; lost++) {
      const saved = this.w.save();
      call();
      this.w.restore(saved);
      this.faults.conflicts -= 1n;
      if (lost === CONFLICTS) rt.fail("Contended");
    }
    return super.commit(call);
  }

  protected override answer(canFail: boolean): rt.Answer {
    return this.askedFor(canFail) ?? "replies";
  }

  /** What a test asked for comes first, also in a trace that starts where the test ended. */
  protected askedFor(canFail: boolean): rt.Answer | undefined {
    if (!canFail) return undefined;
    if (this.takes("requests")) return "loses the request";
    if (this.takes("replies")) return "loses the reply";
    return this.takes("twice") ? "comes twice" : undefined;
  }

  private takes(fault: keyof Faults): boolean {
    if (this.faults[fault] === 0n) return false;
    this.faults[fault] -= 1n;
    return true;
  }

  // ---- what only a test says ----

  /** `clock.at(t)`: it is `t`, and nothing happened on the way. */
  at(t: bigint): null {
    if (t < 0n) rt.stop("E-CLAIM", "a time before the world began");
    this.kernel.set(this.w, t);
    return null;
  }

  /** `clock.advance(d)`: everything that falls due until then happens at its time. */
  advance(d: bigint): null {
    if (d < 0n) rt.stop("E-CLAIM", "time does not go back: `clock.advance` of less than nothing");
    const target = rt.add(this.now(), d);
    let fell = 0;
    for (let due = this.due(); (due[0]?.at ?? target + 1n) <= target; due = this.due()) {
      this.first(due);
      this.settle();
      fell += 1;
      if (fell === this.most) return null;
    }
    this.kernel.set(this.w, target);
    return null;
  }

  /** `tasks.drain()`: time passes until no run sleeps. */
  drain(): null {
    const call = new rt.Follows();
    this.settle(call);
    const isWake = (d: rt.Due) => this.kernel.falls[d.what.kind]?.kind === "wake";
    const isTimer = (d: rt.Due) => this.kernel.falls[d.what.kind]?.kind === "timer";
    for (let due = this.due(); due.some(isWake); due = this.due()) {
      call.turn();
      this.first(due.filter((d) => !isTimer(d)));
      this.settle(call);
    }
    this.kernel.set(this.w, this.now());
    return null;
  }

  /** Of several things that are due at one time a test does the first in the source. */
  protected first(due: readonly rt.Due[]): void {
    this.fall(due[0] as rt.Due);
  }

  /** `crash()`: between two steps of a test nothing is under way but runs that sleep, and those lose nothing. */
  crash(): null {
    return null;
  }

  /** `store.conflict(n)`. */
  conflict(n: bigint): null {
    return this.more("conflicts", n);
  }

  /** `net.duplicate(n)`. */
  duplicate(n: bigint): null {
    return this.more("twice", n);
  }

  /** `net.drop(n, leg)`. */
  drop(n: bigint, leg: { readonly kind: "reply" | "request" }): null {
    return this.more(leg.kind === "reply" ? "replies" : "requests", n);
  }

  private more(fault: keyof Faults, n: bigint): null {
    if (n < 0n || n > HALF) rt.stop("E-CLAIM", "a count of faults is from 0 to 2^32 - 1");
    this.faults[fault] += n;
    return null;
  }

  // ---- chance ----

  /** The seed of the world, unless it goes on from another's; `seeded` where a `random.seed(n)` stands for its words. */
  from(seed: bigint, seeded = this.seeded): void {
    this.count("seed", () => seed);
    if (!seeded) this.count("words", () => seed);
  }

  /** `random.seed(n)`. */
  seed(n: bigint): null {
    this.count("words", () => n & WORD);
    this.seeded = true;
    return null;
  }

  private word(): bigint {
    return new Rng(this.count("words", (w) => (w + 0x9e3779b97f4a7c15n) & WORD)).next();
  }

  private twoWords(): bigint {
    const high = this.word();
    return (high << 64n) | this.word();
  }

  randomInt(range: rt.Range): bigint {
    const last = range.inclusive ? range.hi : range.hi - 1n;
    if (last < range.lo) rt.stop("E-CLAIM", "a number of an empty range");
    return range.lo + (this.twoWords() % (last - range.lo + 1n));
  }

  randomToken(): string {
    return this.twoWords().toString(16).padStart(32, "0");
  }
}
