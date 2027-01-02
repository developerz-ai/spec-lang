// The spec-lang runtime of the TypeScript printer: a pass over a run of a task, from the beginning of its body, in which
// a step that the journal knows is not made again.

import { type Attempt, tryCall, unwrap } from "./attempt.ts";
import type { OrdMap } from "./collections.ts";
import { Blocked, stop } from "./failure.ts";
import { none, type Option, some } from "./values.ts";
import { failure, type RuleInfo } from "./world.ts";

/**
 * What a journal keeps of a step, by the kind of its site; of an `all` or a `race` also when it began, and of a call of a
 * task the run that it waits for, until that has ended.
 */
export type Entry =
  | { readonly kind: string; readonly gave: Attempt<unknown> }
  | { readonly kind: "Since"; readonly at: bigint }
  | { readonly kind: "Waits"; readonly on: unknown };

/** One start of a task, as far as a pass needs to know. */
export interface Run {
  /** As the printed record calls it: `number` is a word of TypeScript. */
  readonly number_: bigint;
  /** The arguments: none, the one, or a tuple. */
  /** By the names of the parameters. */
  readonly args: object;
  /** When the attempt began. */
  readonly began: Option<bigint>;
  readonly end: { readonly kind: "Live" | "Well" | "Failed" };
}

/** `run.attempt`, `run.due` and `run.key`. */
export interface Facts {
  readonly attempt: bigint;
  readonly due: bigint;
  readonly key: string;
}

/** The runs of one task, by key, and what takes one from its start to its end. */
export interface TaskRuns<W> {
  readonly task: RuleInfo<W>;
  /** Fails when who calls may not. */
  readonly access: ((w: W, args: readonly unknown[]) => void) | undefined;
  runs(w: W): OrdMap<unknown, Run>;
  start(w: W, args: readonly unknown[]): Started;
  /** The attempt begins now. */
  began(w: W, key: unknown): unknown;
  noted(w: W, key: unknown, path: readonly bigint[]): Option<Entry>;
  note(w: W, key: unknown, path: readonly bigint[], entry: Entry): unknown;
  /** It sleeps no more. */
  wake(w: W, key: unknown): unknown;
  well(w: W, key: unknown, reply: unknown): unknown;
  /** An attempt failed; true when the run did too. */
  failed(w: W, key: unknown, error: string, shown: string, direct: boolean): boolean;
  /** Where a body asks for them. */
  facts?(w: W, key: unknown): Facts;
  /** The run ended so, and who waits for it goes on: of a task that others call. */
  ended?(w: W, key: unknown, reply: Attempt<unknown>): unknown;
  /** The run waits for these, until then at most; true when nothing is left that could end one of them. */
  hold?(w: W, key: unknown, on: readonly unknown[], until: Option<bigint>): boolean;
  /** `@within(limit, over)`, from the beginning of an attempt. */
  readonly within: { readonly limit: bigint; readonly over: "stop" | "refuse" | "report" } | undefined;
  /** Of a task that asks the outside in an app: its key as `tasks.dead` has it, and a sleep until then or no more. */
  readonly asks?: { said(w: W, key: unknown): string; sleep?(w: W, key: unknown, until: Option<bigint>): unknown };
}

/** What a start did: began a run, joined one that lives, or found the reply of one that ended well. */
export type Started =
  | { readonly kind: "Began"; readonly key: unknown }
  | { readonly kind: "Joined"; readonly key: unknown }
  | { readonly kind: "Known"; readonly reply: unknown };

/** Where in the body of a task a pass is: in one branch of it. */
export interface Strand<W> {
  readonly of: TaskRuns<W>;
  readonly key: unknown;
  /** The number of a step and of a branch, for every block around this branch. */
  readonly path: readonly bigint[];
  steps: bigint;
  looks: bigint;
  /** How many new steps it may still make. */
  left: number;
}

/** That it wants a step more than it may make, or waits for a call to the outside: one that was out before, or its own. */
type Waiting = "paused" | "away" | "asked";

/** How a pass ends before its body does: no failure, so no `else` sees it. */
export class PassEnd extends Error {
  constructor(readonly end: Waiting | "enough" | "overrun" | "held") {
    super(`the pass is ${end}`);
  }
}

/** Nothing is left to do before a run in `on` has ended, or before `until`. */
class Held extends PassEnd {
  constructor(
    readonly on: readonly unknown[],
    readonly until?: bigint,
  ) {
    super("held");
  }
}

/** The sooner of two times that may not be there. */
const sooner = (a: bigint | undefined, b: bigint | undefined): bigint | undefined =>
  a === undefined || (b !== undefined && b < a) ? b : a;

/** The end of an attempt, and the arguments of its run. */
export interface Ended {
  readonly args: readonly unknown[];
  readonly reply: Attempt<unknown>;
}

/** What the step gave that wrote the entry. */
function given(entry: Entry): unknown {
  return "gave" in entry ? unwrap(entry.gave) : stop("E-RUNTIME", "a journal that no step wrote");
}

const NOTHING: Attempt<unknown> = { kind: "Ok", value: null };

const failed = (name: string): Attempt<never> => ({ kind: "Err", error: { name, data: [] } });

export interface Pending {
  readonly calls: readonly unknown[];
  readonly until?: bigint | undefined;
}
export const NOBODY: Pending = { calls: [] };

/** What printed tasks call: each belongs to the pass that is under way in the world `w`. */
export abstract class Passes<W> {
  private strand: Strand<W> | undefined;
  /** What the pass waits for so far: calls to the outside, and until when the first `race` in which a branch waits. */
  protected pending: Pending = NOBODY;

  constructor(readonly w: W) {}

  abstract now(): bigint;
  /** One of `n` that could come next. */
  protected abstract pick(n: number): number;

  // ---- steps ----

  /** A call of a rule by a task, made once. */
  step<A extends readonly unknown[], T>(site: string, rule: (w: W, ...args: A) => T, ...args: A): T {
    return this.make(site, () => this.called(rule, args));
  }

  /** `rule(...args)` from a task: a call from outside. */
  protected abstract called<A extends readonly unknown[], T>(rule: (w: W, ...args: A) => T, args: A): T;

  /** Any other step, made once: a start, a read of the clock or of chance, a call to the outside in a test. */
  make<T>(site: string, make: () => T): T {
    const s = this.here();
    const number = s.steps++;
    return this.journalled(s, number, site, () => {
      this.mayStep(s);
      s.left -= 1;
      return tryCall(make);
    });
  }

  /**
   * A call of a task that has a run of its own: what that comes to. For as long as it has not ended the journal has
   * `waits` of its key, and the pass ends here.
   */
  wait<T>(site: string, start: () => Started, waits: (key: unknown) => Entry): T {
    const s = this.here();
    const entry = this.noted(s, [s.steps++], () => {
      this.mayStep(s);
      s.left -= 1;
      const started = tryCall(start);
      if (started.kind === "Err") return { kind: site, gave: started };
      if (started.value.kind === "Known") return { kind: site, gave: { kind: "Ok", value: started.value.reply } };
      return waits(started.value.key);
    });
    if ("on" in entry) throw new Held([entry.on]);
    return given(entry) as T;
  }

  /** What a body asks of the run that the pass is over. */
  facts(): Facts {
    const { of, key } = this.here();
    return of.facts?.(this.w, key) ?? stop("E-RUNTIME", "a fact of a run that no kernel keeps");
  }

  /** A read of the world by the task itself, the same in every pass over it. */
  look<T>(site: string, read: () => T): T {
    const s = this.strand;
    // The access of a task is asked before a direct call has a run.
    if (s === undefined) return read();
    s.looks += 1n;
    return this.journalled(s, -s.looks, site, () => tryCall(read));
  }

  /** Every branch, a step of any of them at a time: the tuple of what they give, or the failure of the first. */
  all<T extends readonly unknown[]>(site: string, branches: { readonly [K in keyof T]: () => T[K] }): T {
    return this.block(site, branches, true, (ends) => {
      // One that waits for the outside may fail too, and comes first.
      const first = ends.find((e) => (e instanceof PassEnd ? e.end === "away" || e.end === "asked" : e.kind === "Err"));
      if (first !== undefined) return first instanceof PassEnd ? undefined : (first as Attempt<T>);
      const values = ends.flatMap((e) => (!(e instanceof PassEnd) && e.kind === "Ok" ? [e.value] : []));
      return values.length === ends.length ? { kind: "Ok", value: values as unknown as T } : undefined;
    });
  }

  /** The first branch that ends well; the failure of the first one when all fail, `Timeout` when that comes sooner. */
  race<T>(site: string, branches: readonly (() => T)[], timeout?: bigint): T {
    const decide = (ends: readonly (Attempt<T> | PassEnd)[], since: bigint): Attempt<T> | undefined => {
      const over = ends.flatMap((e) => (e instanceof PassEnd ? [] : [e]));
      const well = over.find((e) => e.kind === "Ok");
      if (well !== undefined) return well;
      if (over.length === ends.length) return over[0];
      return timeout !== undefined && this.now() >= since + timeout ? failed("Timeout") : undefined;
    };
    return this.block(site, branches, false, decide, timeout);
  }

  /** A task that a task calls: its steps are of the same run. */
  inline<T>(call: () => T): T {
    const s = this.here();
    const inner = this.branch(s, s.steps++, 0n, s.left);
    try {
      return this.within(inner, call);
    } finally {
      s.left = inner.left;
    }
  }

  protected here(): Strand<W> {
    return this.strand ?? stop("E-RUNTIME", "a step of a task outside of a run");
  }

  private branch(s: Strand<W>, step: bigint, branch: bigint, left: number): Strand<W> {
    return { of: s.of, key: s.key, path: [...s.path, step, branch], steps: 0n, looks: 0n, left };
  }

  private within<T>(inner: Strand<W> | undefined, body: () => T): T {
    const outer = this.strand;
    this.strand = inner;
    try {
      return body();
    } finally {
      this.strand = outer;
    }
  }

  /** What the journal has under this number, or what `make` gives, which is then there. */
  protected journalled<T>(s: Strand<W>, number: bigint, site: string, make: () => Attempt<T>): T {
    return given(this.noted(s, [number], () => ({ kind: site, gave: make() }))) as T;
  }

  private noted(s: Strand<W>, last: readonly bigint[], make: () => Entry): Entry {
    const path = [...s.path, ...last];
    const known = s.of.noted(this.w, s.key, path);
    if (known.kind === "Some") return known.value;
    const entry = make();
    s.of.note(this.w, s.key, path, entry);
    return entry;
  }

  /** Ends the pass where it may make no new step. */
  protected mayStep(s: Strand<W>): void {
    if (s.left <= 0) throw new PassEnd("paused");
    const { within } = s.of;
    const run = s.of.runs(this.w).get(s.key);
    if (within === undefined || run.kind === "none" || run.value.began.kind === "none") return;
    if (this.now() - run.value.began.value <= within.limit || within.over === "report") return;
    throw new PassEnd(within.over === "stop" ? "enough" : "overrun");
  }

  /**
   * `all` and `race`: every branch as far as it gets, then one new step of one that wants it, until `decide` can. One that
   * `gathers` goes on only when no branch waits for a call that was out before: then what it does follows from the
   * replies, and never from which came first. Where each that has not ended waits for a run, so does the block, for
   * `timeout` at most.
   */
  private block<T, B>(
    site: string,
    branches: readonly (() => B)[],
    gathers: boolean,
    decide: (ends: readonly (Attempt<B> | PassEnd)[], since: bigint) => Attempt<T> | undefined,
    timeout?: bigint,
  ): T {
    const s = this.here();
    const number = s.steps++;
    return this.journalled(s, number, site, () => {
      const since = this.since(s, number);
      const before = this.pending;
      while (true) {
        const ends = branches.map((b, i) => this.follow(this.branch(s, number, BigInt(i), 0), b));
        const end = decide(ends, since);
        if (end !== undefined) {
          // Nobody waits any more for what its branches wait for.
          this.pending = before;
          return end;
        }
        const late = timeout === undefined ? undefined : since + timeout;
        this.pending = { calls: this.pending.calls, until: sooner(this.pending.until, late) };
        const live = ends.flatMap((e, i) => (e instanceof PassEnd && e.end === "paused" ? [i] : []));
        const isAway = ends.some((e) => e instanceof PassEnd && e.end === "away");
        const isOver = ends.some((e) => !(e instanceof PassEnd) && e.kind === "Err");
        if (live.length === 0 || (gathers && (isAway || isOver))) {
          if (isAway || ends.some((e) => e instanceof PassEnd && e.end === "asked"))
            throw new PassEnd(isAway ? "away" : "asked");
          const held = ends.filter((e) => e instanceof Held);
          throw new Held(
            held.flatMap((h) => h.on),
            held.reduce((until, h) => sooner(until, h.until), late),
          );
        }
        this.mayStep(s);
        s.left -= 1;
        const next = live[this.pick(live.length)] as number;
        this.follow(this.branch(s, number, BigInt(next), 1), branches[next] as () => B);
      }
    });
  }

  /** When the block with this number began: now, the first time. */
  private since(s: Strand<W>, number: bigint): bigint {
    const entry = this.noted(s, [number, -1n], () => ({ kind: "Since", at: this.now() }));
    return "at" in entry ? entry.at : stop("E-RUNTIME", "a journal that no block wrote");
  }

  /**
   * One branch as far as it gets: it ends, wants a step more than it may make, or waits for a run or for the outside. No
   * other end of a pass begins in a branch: the block asked before the step that it lets a branch make.
   */
  private follow<T>(at: Strand<W>, body: () => T): Attempt<T> | PassEnd {
    try {
      return this.within(at, () => tryCall(body));
    } catch (e) {
      if (e instanceof PassEnd) return e;
      throw e;
    }
  }

  // ---- runs ----

  /** A pass over the attempt of a run that makes at most `left` new steps; how it ended, when it did. */
  protected pass(of: TaskRuns<W>, key: unknown, left: number): Ended | undefined {
    const run = of.runs(this.w).get(key);
    if (run.kind === "none") return undefined;
    const { args: given, began } = run.value;
    // In the order of the parameters: so whoever makes the record puts them.
    const args = Object.values(given);
    if (began.kind === "none") of.began(this.w, key);
    const strand: Strand<W> = { of, key, path: [], steps: 0n, looks: 0n, left };
    try {
      return { args, reply: this.within(strand, () => tryCall(() => of.task.call(this.w, args))) };
    } catch (e) {
      if (!(e instanceof PassEnd)) throw e;
      if (e instanceof Held) this.hold(of, key, e);
      if (e.end === "enough") return { args, reply: NOTHING };
      return e.end === "overrun" ? { args, reply: failed("Overrun") } : undefined;
    }
  }

  /** The run waits for others, unless nothing could ever end one of them. */
  private hold(of: TaskRuns<W>, key: unknown, { on, until }: Held): void {
    const hold = of.hold ?? stop("E-RUNTIME", "a run that nobody thought could wait");
    if (!hold(this.w, key, on, until === undefined ? none : some(until))) return;
    const name = of.task.name;
    throw new Blocked(
      "F-BLOCKED",
      `a run of \`${name}\` waits for one that waits for it, and nothing is left to end either`,
    );
  }

  /** Whether the run ended with this end of an attempt. */
  protected over(of: TaskRuns<W>, key: unknown, reply: Attempt<unknown>, direct: boolean): boolean {
    if (reply.kind === "Ok") of.well(this.w, key, reply.value);
    else {
      const shown = failure.show(reply.error).replace(/^fail /, "");
      if (!of.failed(this.w, key, reply.error.name, shown, direct)) return false;
    }
    of.ended?.(this.w, key, reply);
    return true;
  }

  /** Ends the pass as if it had been stopped here: the step under way is not in the journal. */
  protected pause(): never {
    throw new PassEnd("paused");
  }
}
