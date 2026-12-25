// The spec-lang runtime of the TypeScript printer: the world of an app in which something waits. The time is the
// system's, chance too, and of what may run next the first does.

import type { Attempt } from "./attempt.ts";
import type { Range } from "./collections.ts";
import { stop } from "./failure.ts";
import { Engine, type Fails, type Kernel, read, type Tagged } from "./kernel.ts";
import type { StateInfo } from "./program.ts";
import { NOBODY, PassEnd, type TaskRuns } from "./task.ts";
import type { Type } from "./types.ts";
import { none, some } from "./values.ts";
import type { Machine, RuleInfo } from "./world.ts";

/** What of an app waits, and what its store keeps of that. */
export interface Waits<W> {
  /** Without one the program only keeps replies. */
  readonly kernel: Kernel<W> | undefined;
  /** Something can fall due. */
  readonly falls: boolean;
  readonly tasks: readonly TaskBody<W>[];
  /** The states of the module `kernel`, by name. */
  readonly states: readonly StateInfo<W>[];
  /** What the tasks ask of the outside, each operation once. */
  readonly asks: readonly Ask[];
  readonly journal: Journal;
}

/** An operation that a library makes. */
export interface Ask {
  /** `http.call`. */
  readonly name: string;
  readonly params: readonly { readonly name: string; readonly type: Type }[];
  readonly result: Type;
}

/** What the entries of a journal are read by. */
export interface Journal {
  /** By the kind of an entry: `parcels.bring#2`, and of which type a value is that it gives. */
  readonly sites: Readonly<Record<string, { readonly name: string; readonly gives: Type }>>;
  /** The errors that have data; `named` when it is a record's. */
  readonly errors: Readonly<Record<string, ErrorData>>;
}

export interface ErrorData {
  readonly named: boolean;
  readonly fields: readonly { readonly name: string; readonly type: Type }[];
}

/** What came back from the outside: the value, or nothing where the call was lost. */
export type Came = { readonly value: unknown } | undefined;

/** A call to the outside that is out, or that nobody makes yet. */
export interface Outgoing {
  /** The task, `parcels.bring`, and the number of its run. */
  readonly task: string;
  readonly number: bigint;
  readonly step: readonly bigint[];
  readonly name: string;
  readonly args: readonly unknown[];
  /** The number of the process that makes it. */
  by: bigint | undefined;
  /** The reply, until the run has taken it. */
  came?: { readonly reply: Came };
}

/** A task, by name: a run finishes on the body it began with. */
export interface TaskBody<W> {
  readonly task: string;
  /** The hash of what a pass over a run evaluates by itself. */
  readonly body: string;
  /** The numbers of the runs that live. */
  living(w: W): readonly bigint[];
}

/** What one step was: something that was ready, or something that fell due. */
export type Did = "ran" | "fell";

const same = (a: readonly bigint[], b: readonly bigint[]) => a.length === b.length && a.every((n, i) => n === b[i]);

export class Live<W extends Machine> extends Engine<W> {
  /** The calls to the outside, in the order in which the runs came to them. */
  calls: readonly Outgoing[] = [];
  /** The run whose pass it is, the calls that were out before it, and those that it still waits for. */
  private run: { readonly of: TaskRuns<W>; readonly key: unknown; readonly number: bigint } | undefined;
  private before: ReadonlySet<Outgoing> = new Set();

  protected pick(): number {
    return 0;
  }

  randomInt(range: Range): bigint {
    const last = range.inclusive ? range.hi : range.hi - 1n;
    if (last < range.lo) stop("E-CLAIM", "a number of an empty range");
    return range.lo + (this.twoWords() % (last - range.lo + 1n));
  }

  randomToken(): string {
    return this.twoWords().toString(16).padStart(32, "0");
  }

  private twoWords(): bigint {
    const [high = 0n, low = 0n] = crypto.getRandomValues(new BigUint64Array(2));
    return (high << 64n) | low;
  }

  /** The world begins: whatever is in it is where it is since `now`, and no timer was due before. */
  start(now: bigint): void {
    // As many bits as a number of any JSON has.
    this.count("seed", () => (this.twoWords() & 0xffff_ffff_ffff_ffffn) >> 11n);
    this.reach(now);
    for (const p of this.kernel.placed) p.settle(this.w, now);
  }

  /** The number that was drawn when this world began. */
  store(): bigint {
    return this.kernel.counters.get(this.w).seed;
  }

  /** It is `now`: nothing is due before. */
  reach(now: bigint): void {
    this.kernel.set(this.w, now);
  }

  /** When the next thing falls due. */
  next(): bigint | undefined {
    return this.due()[0]?.at;
  }

  /** Whether `advance` would do something. */
  busy(until: bigint): boolean {
    return this.ready().length > 0 || (this.next() ?? until + 1n) <= until;
  }

  /** Does the first thing that is ready, else the first that is due at `until` or before. */
  advance(until: bigint): Did | undefined {
    const [turn] = this.ready();
    if (turn !== undefined) {
      this.perform(turn);
      return "ran";
    }
    const [due] = this.due();
    if (due === undefined || due.at > until) return undefined;
    this.fall(due);
    const fall = this.kernel.falls[due.what.kind];
    if (fall?.kind === "wake") this.timeIsOver(fall.runs, read(due.what, "key"));
    return "fell";
  }

  /** A call of a rule by the app's user. */
  call(rule: RuleInfo<W>, args: readonly unknown[]): Attempt<unknown> {
    return this.outside(rule, args);
  }

  // ---- calls to the outside ----

  /** What may run now: a run whose calls are out, and none has a reply, would come to nothing new. */
  private ready(): readonly Tagged[] {
    const ready = this.kernel.ready(this.w);
    if (this.calls.length === 0) return ready;
    return ready.filter((turn) => {
      const of = this.kernel.tasks[turn.kind];
      return of === undefined || !this.holds(of, read(turn, "number_") as bigint);
    });
  }

  private holds(of: TaskRuns<W>, number: bigint): boolean {
    const own = this.calls.filter((c) => c.task === of.task.id && c.number === number);
    return own.length > 0 && own.every((c) => c.came === undefined);
  }

  /** A run slept until its `race` was over: it is looked at though its calls are still out. */
  private timeIsOver(of: TaskRuns<W>, key: unknown): void {
    const run = of.runs(this.w).get(key);
    if (run.kind === "none" || !this.holds(of, run.value.number_)) return;
    const isIts = (t: Tagged) => this.kernel.tasks[t.kind] === of && read(t, "number_") === run.value.number_;
    const turn = this.kernel.ready(this.w).find(isIts);
    if (turn !== undefined) this.perform(turn);
  }

  /** A pass over a run leaves of its calls those that it still waits for. */
  override perform(turn: Tagged): void {
    const of = this.kernel.tasks[turn.kind];
    if (of?.asks === undefined) {
      super.perform(turn);
      return;
    }
    const [number, key] = [read(turn, "number_") as bigint, read(turn, "key")];
    this.run = { of, key, number };
    this.before = new Set(this.calls);
    this.pending = NOBODY;
    super.perform(turn);
    this.run = undefined;
    const { calls, until } = this.pending;
    this.calls = this.calls.filter((c) => c.task !== of.task.id || c.number !== number || calls.includes(c));
    if (until !== undefined && this.holds(of, number)) of.asks.sleep?.(this.w, key, some(until));
  }

  override ask<T>(site: string, name: string, fails: Fails, args: readonly unknown[], _call: () => T): T {
    const s = this.here();
    const number = s.steps++;
    return this.journalled(s, number, site, (): Attempt<T> => {
      const run = this.run;
      if (run === undefined) stop("E-RUNTIME", "a call to the outside by no run");
      const step = [...s.path, number];
      const task = run.of.task.id;
      const out = this.calls.find((c) => c.task === task && c.number === run.number && same(c.step, step));
      if (out === undefined) {
        this.mayStep(s);
        const call: Outgoing = { task, number: run.number, step, name, args, by: undefined };
        this.calls = [...this.calls, call];
        this.waitFor(call);
        throw new PassEnd("asked");
      }
      if (out.came === undefined) {
        this.waitFor(out);
        throw new PassEnd(this.before.has(out) ? "away" : "asked");
      }
      const { reply } = out.came;
      if (reply !== undefined) return { kind: "Ok", value: reply.value as T };
      if (fails === undefined) stop("E-CLAIM", "the outside gave no value of the type");
      return { kind: "Err", error: { name: fails, data: [] } };
    });
  }

  private waitFor(call: Outgoing): void {
    this.pending = { ...this.pending, calls: [...this.pending.calls, call] };
  }

  /** The key of a run that lives, as `tasks.dead` has it. */
  said({ task, number }: Outgoing): string | undefined {
    const [of, key] = this.runOf(task, number) ?? [];
    return of?.asks?.said(this.w, key);
  }

  /** The reply to a call: its run sleeps no more. */
  arrive(call: Outgoing, reply: Came): void {
    call.came = { reply };
    const [of, key] = this.runOf(call.task, call.number) ?? [];
    of?.asks?.sleep?.(this.w, key, none);
  }

  private runOf(task: string, number: bigint): readonly [TaskRuns<W>, unknown] | undefined {
    const of = Object.values(this.kernel.tasks).find((t) => t.task.id === task);
    const found = of === undefined ? undefined : [...of.runs(this.w)].find(([, run]) => run.number_ === number);
    return of === undefined || found === undefined ? undefined : [of, found[0]];
  }
}
