// The spec-lang runtime of the TypeScript printer: what happens between commits. The states and most of what changes
// them are the program's own, in its module `kernel`; here is what no function of a program says: what is one commit,
// and what comes next.

import { type Attempt, tryCall, unwrap } from "./attempt.ts";
import type { Range } from "./collections.ts";
import { fail, stop } from "./failure.ts";
import { Passes, type TaskRuns } from "./task.ts";
import { equal } from "./values.ts";
import type { Event, Machine, RuleInfo } from "./world.ts";

/** A state of the module `kernel`. */
export interface Cell<W, T> {
  get(w: W): T;
  set(w: W, v: T): void;
}

export interface Counters {
  readonly commits: bigint;
  readonly starts: bigint;
  readonly ids: bigint;
  readonly seed: bigint;
  readonly words: bigint;
}

/** A value of a sum, whose fields are read by the names the table has for them. */
export interface Tagged {
  readonly kind: string;
}

/** Whom an item of the queue calls. */
export interface Wait<W> {
  readonly rule: RuleInfo<W>;
  /** It is a delivery of an event; else a call that a run left behind. */
  readonly event: boolean;
  /** For each parameter the item's field that it takes, none for its default. */
  readonly args: readonly (string | undefined)[];
}

export interface Queued {
  readonly commit: bigint;
  readonly item: Tagged;
}

/** Something that falls due. */
export type Fall<W> =
  | {
      readonly kind: "timer";
      readonly rule: RuleInfo<W>;
      fired(w: W): unknown;
      /** What changes nothing now changes nothing at a later time either, in the same states. */
      readonly timeless: boolean;
    }
  | { readonly kind: "deadline"; readonly rule: RuleInfo<W>; readonly args: readonly string[] }
  | { readonly kind: "wake"; readonly runs: TaskRuns<W> };

export interface Due {
  readonly at: bigint;
  readonly what: Tagged;
}

/** Which state, function and rule of the module `kernel` is what. */
export interface Kernel<W> {
  readonly now: Cell<W, bigint>;
  readonly counters: Cell<W, Counters>;
  /** What may run now, in order: `Asked(number)` of the queue, or `(number, key)` of a run. */
  ready(w: W): readonly Tagged[];
  /** Whose turn it is, by the whole name of the rule. */
  who(w: W, turn: Tagged): string;
  /** How much is under way: deliveries that wait, and runs that have not ended. */
  unfinished(w: W): bigint;
  /** Takes one out of the queue. */
  take(w: W, at: bigint): Queued;
  /** By the kind of an item. */
  readonly waits: Readonly<Record<string, Wait<W>>>;
  /** What falls due, the first first. */
  due(w: W): readonly Due[];
  /** By the kind of what falls due. */
  readonly falls: Readonly<Record<string, Fall<W>>>;
  /** Sets the time: each timer is due next at its first time after it. */
  set(w: W, to: bigint): unknown;
  /** Whatever is still under way is gone. */
  forget(w: W): unknown;
  /** Makes again what follows from the runs, and what no store has. */
  readonly index: ((w: W) => unknown) | undefined;
  /** The call that a crash is in a trace. */
  readonly crash: RuleInfo<W> | undefined;
  /** By the kind of a turn. */
  readonly tasks: Readonly<Record<string, TaskRuns<W>>>;
  /** The rules that a task calls, by the function that each is. */
  readonly called: ReadonlyMap<unknown, RuleInfo<W>>;
  /** The state `state` was written from outside every rule: each place in it is where it is since `now`. */
  readonly placed: readonly { readonly state: string; settle(w: W, now: bigint): void }[];
  /** The lengths of time that the program names. */
  readonly durations: readonly bigint[];
}

/** A call to the outside that can be lost, and what it fails with then. */
export type Fails = string | undefined;

/** How a call to the outside ends. */
export type Answer = "replies" | "loses the request" | "loses the reply" | "comes twice" | "crashes";

/** The most turns that may follow one call. */
const MOST = 100_000;
/** Who keeps it going is asked in so many turns at the end. A circle comes round in them. */
const LAST = 1_000;

const HALF = (1n << 32n) - 1n;

/** The property that a table names. One that is not there is a mistake of the printer, and no value. */
export const read = (v: Tagged, name: string): unknown => {
  if (!Object.hasOwn(v, name)) stop("E-RUNTIME", `${v.kind} has no ${name}`);
  return (v as unknown as Record<string, unknown>)[name];
};

/** The run whose end a call from outside waits for. */
interface Awaited<W> {
  readonly of: TaskRuns<W>;
  readonly key: unknown;
  /** The call began it: it is one attempt, and nobody else hears of it. */
  readonly direct: boolean;
  end?: Attempt<unknown>;
}

/** What follows one call: each turn, and what falls due while the call waits. */
export class Follows {
  private turns = 0;
  /** Whose turn among the last left as much under way as there was. */
  readonly going = new Set<string>();

  /** One turn more, or an answer to a call that nothing ever ends. Whether it is one of the last. */
  turn(): boolean {
    if (this.turns === MOST) stop("E-RUNTIME", `${this.endless()}: ${MOST} turns followed one call`);
    this.turns += 1;
    return this.turns > MOST - LAST;
  }

  private endless(): string {
    const names = [...this.going].sort().map((name) => `\`${name}\``);
    const last = names.pop();
    if (last === undefined) return "what waits does not come to an end";
    if (names.length === 0) return `${last} starts again and again`;
    return `${names.join(", ")} and ${last} start each other again and again`;
  }
}

/** Calls a program from outside and performs what waits, in one world. */
export abstract class Engine<W extends Machine> extends Passes<W> {
  private awaited: Awaited<W> | undefined;

  constructor(
    w: W,
    readonly kernel: Kernel<W>,
  ) {
    super(w);
  }

  /** What a call from outside came to; only a trace keeps it. */
  protected happened(_event: Event, _reply: Attempt<unknown>): void {}

  /** An item left the queue. */
  protected taken(_item: Queued): void {}

  /** How the next call to the outside ends. */
  protected answer(_canFail: boolean): Answer {
    return "replies";
  }

  /** How many new steps one turn of a run makes. */
  protected newSteps(): number {
    return Number.POSITIVE_INFINITY;
  }

  now(): bigint {
    return this.kernel.now.get(this.w);
  }

  /** `random.int(lo..=hi)`. */
  abstract randomInt(range: Range): bigint;
  /** `random.token()`. */
  abstract randomToken(): string;

  /** `Id.fresh()`: of one seed no two are equal, and their order says nothing. */
  freshId(): bigint {
    const n = this.count("ids", (ids) => ids + 1n);
    if (n > HALF) stop("E-RUNTIME", "2^32 fresh ids were taken");
    const low = this.kernel.counters.get(this.w).seed & HALF;
    return HALF + 1n + (((n ^ low) * 0x9e3779b1n) & HALF);
  }

  // ---- calls ----

  /** A call from outside every rule: one commit, or nothing at all. */
  commit<T>(call: () => T): T {
    const value = call();
    this.committed();
    return value;
  }

  private committed(): void {
    this.count("commits", (n) => n + 1n);
  }

  /**
   * A commit from outside, and the arguments that `call` was made with once all are there. One whose default failed is no
   * call: it has none, and is no step of a trace.
   */
  private filling<T>(rule: RuleInfo<W>, given: readonly unknown[], call: (args: readonly unknown[]) => T) {
    let args: readonly unknown[] | undefined;
    const reply = tryCall(() =>
      this.commit(() => {
        args = undefined;
        args = this.fill(rule, given);
        return call(args);
      }),
    );
    return { reply, args };
  }

  protected called<A extends readonly unknown[], T>(rule: (w: W, ...args: A) => T, given: A): T {
    const info = this.kernel.called.get(rule) as RuleInfo<W>;
    const { reply, args } = this.filling(info, given, (all) => rule(this.w, ...(all as A)));
    if (args !== undefined) this.happened(this.event(info, args), reply);
    return unwrap(reply);
  }

  /** The rule called from outside, and what it came to. */
  protected outside(rule: RuleInfo<W>, given: readonly unknown[]): Attempt<unknown> {
    const { reply, args } = this.filling(rule, given, (all) => rule.call(this.w, all));
    if (args !== undefined) this.happened(this.event(rule, args), reply);
    return reply;
  }

  /** The start of a task from outside; its step in a trace, when a kept reply answers it or it is refused. */
  protected begin(of: TaskRuns<W>, given: readonly unknown[]): Attempt<unknown> {
    const { reply, args } = this.filling(of.task, given, (all) => of.start(this.w, all));
    if (args === undefined) return reply;
    if (reply.kind === "Err") {
      this.happened(this.event(of.task, args), reply);
    } else if (reply.value.kind === "Known") {
      this.happened(this.event(of.task, args), { kind: "Ok", value: reply.value.reply });
    }
    return reply;
  }

  /** A rule from outside, or the start of a task. */
  callOrBegin(rule: RuleInfo<W>, args: readonly unknown[]): void {
    const task = Object.values(this.kernel.tasks).find((t) => t.task === rule);
    if (task === undefined) this.outside(rule, args);
    else this.begin(task, args);
  }

  /** The arguments of a call, before it is made: the default of what is not given may read the world. */
  private fill(rule: RuleInfo<W>, given: readonly unknown[]): readonly unknown[] {
    const args: unknown[] = [];
    for (const [i, p] of rule.params.entries()) {
      args.push(given[i] === undefined ? (p.default ?? p.fills)?.(this.w, args) : given[i]);
    }
    return args;
  }

  /** A call as a trace records it. For whom a task does a step is no part of it. */
  private event(rule: RuleInfo<W>, args: readonly unknown[]): Event {
    const step = rule.onBehalf === undefined ? { rule, args } : { rule: rule.onBehalf, args: args.slice(1) };
    return step as unknown as Event;
  }

  /** Changes a number of the world; gives what it was. */
  protected count(which: keyof Counters, change: (n: bigint) => bigint): bigint {
    const { counters } = this.kernel;
    const old = counters.get(this.w);
    counters.set(this.w, { ...old, [which]: change(old[which]) });
    return old[which];
  }

  /** A call to the outside: its request or its reply may be lost, and it may arrive twice. */
  send<T>(fails: Fails, call: () => T): T {
    const how = this.answer(fails !== undefined);
    if (how === "loses the request") fail(fails ?? "Lost");
    const reply = call();
    if (how === "comes twice") call();
    if (how === "loses the reply") fail(fails ?? "Lost");
    if (how === "crashes") this.pause();
    return reply;
  }

  /** A step of a task that asks the outside: `name` with `args`. `call` makes it in a test, which has the reply at once. */
  ask<T>(site: string, _name: string, fails: Fails, _args: readonly unknown[], call: () => T): T {
    return this.make(site, () => this.send(fails, call));
  }

  // ---- the queue ----

  /** Runs what waits, and what that causes, until nothing does: all that follows a call, or more of it. */
  settle(call = new Follows()): void {
    const { kernel, w } = this;
    for (let turns = kernel.ready(w); turns.length > 0; turns = kernel.ready(w)) {
      const turn = turns[this.pick(turns.length)] as Tagged;
      if (!call.turn()) {
        this.perform(turn);
        continue;
      }
      const [who, before] = [kernel.who(w, turn), kernel.unfinished(w)];
      this.perform(turn);
      if (kernel.unfinished(w) >= before) call.going.add(who);
    }
  }

  /** Runs one of what is ready. */
  perform(turn: Tagged): void {
    const of = this.kernel.tasks[turn.kind];
    if (of !== undefined) {
      this.goOn(of, read(turn, "key"));
      return;
    }
    const item = this.kernel.take(this.w, read(turn, "number_") as bigint);
    this.taken(item);
    this.deliver(item);
  }

  /** Calls whom an item waits for. When that refuses, the delivery was made all the same. */
  deliver({ item }: Queued): void {
    const wait = this.kernel.waits[item.kind] as Wait<W>;
    this.callOrBegin(
      wait.rule,
      wait.args.map((name) => (name === undefined ? undefined : read(item, name))),
    );
  }

  /** Goes on with a run, and ends it when its attempt was the last. */
  private goOn(of: TaskRuns<W>, key: unknown): void {
    const ended = this.pass(of, key, this.newSteps());
    const awaited = this.awaited?.of === of && equal(this.awaited.key, key) ? this.awaited : undefined;
    const direct = awaited?.direct === true;
    if (ended === undefined || !this.over(of, key, ended.reply, direct)) return;
    if (awaited !== undefined) awaited.end = ended.reply;
    if (direct) return;
    this.committed();
    this.happened(this.event(of.task, ended.args), ended.reply);
  }

  /**
   * A task called from outside: one attempt, to its end, or what the run of its key comes to when that lives. `access`
   * asks who may.
   */
  protected attempt(of: TaskRuns<W>, args: readonly unknown[]): unknown {
    of.access?.(this.w, args);
    const started = of.start(this.w, args);
    if (started.kind === "Known") return started.reply;
    const direct = started.kind === "Began";
    const ended = direct ? this.pass(of, started.key, Number.POSITIVE_INFINITY) : undefined;
    if (ended === undefined) return unwrap(this.endOf({ of, key: started.key, direct }));
    this.over(of, started.key, ended.reply, true);
    return unwrap(ended.reply);
  }

  /** All that waits runs, and when nothing does, the first thing that is due happens, until the run has ended. */
  private endOf(run: Awaited<W>): Attempt<unknown> {
    this.awaited = run;
    const call = new Follows();
    this.settle(call);
    while (run.end === undefined) {
      const due = this.due()[0] ?? stop("E-RUNTIME", "a run that nothing ends");
      // What a timer causes on the way follows its ring and not the call.
      const isRing = this.kernel.falls[due.what.kind]?.kind === "timer";
      if (!isRing) call.turn();
      this.fall(due);
      this.settle(isRing ? undefined : call);
    }
    this.awaited = undefined;
    return run.end;
  }

  // ---- time ----

  /** What falls due and may, the first first. */
  protected due(): readonly Due[] {
    return this.kernel.due(this.w);
  }

  /** Does something that is due. */
  protected fall({ at, what }: Due): void {
    const now = this.now();
    this.kernel.now.set(this.w, now < at ? at : now);
    const fall = this.kernel.falls[what.kind] as Fall<W>;
    if (fall.kind === "wake") {
      fall.runs.wake(this.w, read(what, "key"));
    } else if (fall.kind === "deadline") {
      const args = fall.args.map((name) => read(what, name));
      // Nobody calls it, so it loses no race.
      const value = fall.rule.call(this.w, args);
      this.committed();
      this.happened(this.event(fall.rule, args), { kind: "Ok", value });
    } else {
      fall.fired(this.w);
      this.fire(fall.rule);
    }
  }

  /** The time of a timer came. */
  protected fire(rule: RuleInfo<W>): void {
    this.callOrBegin(rule, []);
  }
}
