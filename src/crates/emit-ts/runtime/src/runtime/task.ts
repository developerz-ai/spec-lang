// The spec-lang runtime of the TypeScript printer: a pass over a run of a task, from the beginning of its body, in which
// a step that the journal knows is not made again.

import { type Attempt, tryCall, unwrap } from "./attempt.ts";
import type { OrdMap } from "./collections.ts";
import { stop } from "./failure.ts";
import type { Option } from "./values.ts";
import { failure, type RuleInfo } from "./world.ts";

/** What a journal keeps of a step, by the kind of its site; of an `all` or a `race` also when it began. */
export type Entry =
  | { readonly kind: string; readonly gave: Attempt<unknown> }
  | { readonly kind: "Since"; readonly at: bigint };

/** One start of a task, as far as a pass needs to know. */
export interface Run {
  /** The arguments: none, the one, or a tuple. */
  readonly args: unknown;
  /** When the attempt began. */
  readonly began: Option<bigint>;
  readonly end: { readonly kind: "Live" | "Well" | "Failed" };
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
  /** `@within(limit, over)`, from the beginning of an attempt. */
  readonly within: { readonly limit: bigint; readonly over: "stop" | "refuse" | "report" } | undefined;
}

/** What a start did: began a run, joined one that lives, or found the reply of one that ended well. */
export type Started =
  | { readonly kind: "Began"; readonly key: unknown }
  | { readonly kind: "Joined" }
  | { readonly kind: "Known"; readonly reply: unknown };

/** Where in the body of a task a pass is: in one branch of it. */
interface Strand<W> {
  readonly of: TaskRuns<W>;
  readonly key: unknown;
  /** The number of a step and of a branch, for every block around this branch. */
  readonly path: readonly bigint[];
  steps: bigint;
  looks: bigint;
  /** How many new steps it may still make. */
  left: number;
}

/** How a pass ends before its body does: no failure, so no `else` sees it. */
class PassEnd extends Error {
  constructor(readonly end: "paused" | "enough" | "overrun") {
    super(`the pass is ${end}`);
  }
}

/** The end of an attempt, and the arguments of its run. */
export interface Ended {
  readonly args: readonly unknown[];
  readonly reply: Attempt<unknown>;
}

const NOTHING: Attempt<unknown> = { kind: "Ok", value: null };

const failed = (name: string): Attempt<never> => ({ kind: "Err", error: { name, data: [] } });

/** What printed tasks call: each belongs to the pass that is under way in the world `w`. */
export abstract class Passes<W> {
  private strand: Strand<W> | undefined;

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

  /** Any other step, made once: a start, a call to the outside, a read of the clock or of chance. */
  make<T>(site: string, make: () => T): T {
    const s = this.here();
    const number = s.steps++;
    return this.journalled(s, number, site, () => {
      this.mayStep(s);
      s.left -= 1;
      return tryCall(make);
    });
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
    return this.block(site, branches, (ends) => {
      const bad = ends.find((e) => e?.kind === "Err");
      if (bad !== undefined) return bad as Attempt<T>;
      const values = ends.flatMap((e) => (e?.kind === "Ok" ? [e.value] : []));
      return values.length === ends.length ? { kind: "Ok", value: values as unknown as T } : undefined;
    });
  }

  /** The first branch that ends well; the failure of the first one when all fail, `Timeout` when that comes sooner. */
  race<T>(site: string, branches: readonly (() => T)[], timeout?: bigint): T {
    return this.block(site, branches, (ends, since) => {
      const well = ends.find((e) => e?.kind === "Ok");
      if (well !== undefined) return well;
      if (ends.every((e) => e !== undefined)) return ends[0];
      return timeout !== undefined && this.now() >= since + timeout ? failed("Timeout") : undefined;
    });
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

  private here(): Strand<W> {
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
  private journalled<T>(s: Strand<W>, number: bigint, site: string, make: () => Attempt<T>): T {
    const path = [...s.path, number];
    const known = s.of.noted(this.w, s.key, path);
    if (known.kind === "Some" && "gave" in known.value) return unwrap(known.value.gave as Attempt<T>);
    const gave = make();
    s.of.note(this.w, s.key, path, { kind: site, gave });
    return unwrap(gave);
  }

  /** Ends the pass where it may make no new step. */
  private mayStep(s: Strand<W>): void {
    if (s.left <= 0) throw new PassEnd("paused");
    const { within } = s.of;
    const run = s.of.runs(this.w).get(s.key);
    if (within === undefined || run.kind === "none" || run.value.began.kind === "none") return;
    if (this.now() - run.value.began.value <= within.limit || within.over === "report") return;
    throw new PassEnd(within.over === "stop" ? "enough" : "overrun");
  }

  /** `all` and `race`: every branch as far as it gets, then one new step of one that wants it, until `decide` can. */
  private block<T, B>(
    site: string,
    branches: readonly (() => B)[],
    decide: (ends: readonly (Attempt<B> | undefined)[], since: bigint) => Attempt<T> | undefined,
  ): T {
    const s = this.here();
    const number = s.steps++;
    return this.journalled(s, number, site, () => {
      const since = this.since(s, number);
      while (true) {
        const ends = branches.map((b, i) => this.follow(this.branch(s, number, BigInt(i), 0), b));
        const end = decide(ends, since);
        if (end !== undefined) return end;
        this.mayStep(s);
        s.left -= 1;
        const live = branches.map((_, i) => i).filter((i) => ends[i] === undefined);
        const next = live[this.pick(live.length)] as number;
        this.follow(this.branch(s, number, BigInt(next), 1), branches[next] as () => B);
      }
    });
  }

  /** When the block with this number began: now, the first time. */
  private since(s: Strand<W>, number: bigint): bigint {
    const path = [...s.path, number, -1n];
    const known = s.of.noted(this.w, s.key, path);
    if (known.kind === "Some" && "at" in known.value) return known.value.at;
    const at = this.now();
    s.of.note(this.w, s.key, path, { kind: "Since", at });
    return at;
  }

  /**
   * One branch as far as it gets; undefined when it wants a step more than it may make. No other end of a pass begins
   * in a branch: the block asked before the step that it lets a branch make.
   */
  private follow<T>(at: Strand<W>, body: () => T): Attempt<T> | undefined {
    try {
      return this.within(at, () => tryCall(body));
    } catch (e) {
      if (e instanceof PassEnd) return undefined;
      throw e;
    }
  }

  // ---- runs ----

  /** A pass over the attempt of a run that makes at most `left` new steps; how it ended, when it did. */
  protected pass(of: TaskRuns<W>, key: unknown, left: number): Ended | undefined {
    const run = of.runs(this.w).get(key);
    if (run.kind === "none") return undefined;
    const { args: kept, began } = run.value;
    const count = of.task.params.length;
    const args = count === 0 ? [] : count === 1 ? [kept] : (kept as readonly unknown[]);
    if (began.kind === "none") of.began(this.w, key);
    const strand: Strand<W> = { of, key, path: [], steps: 0n, looks: 0n, left };
    try {
      return { args, reply: this.within(strand, () => tryCall(() => of.task.call(this.w, args))) };
    } catch (e) {
      if (!(e instanceof PassEnd)) throw e;
      if (e.end === "paused") return undefined;
      return { args, reply: e.end === "enough" ? NOTHING : failed("Overrun") };
    }
  }

  /** Whether the run ended with this end of an attempt. */
  protected over(of: TaskRuns<W>, key: unknown, reply: Attempt<unknown>, direct: boolean): boolean {
    if (reply.kind === "Err")
      return of.failed(this.w, key, reply.error.name, failure.show(reply.error).replace(/^fail /, ""), direct);
    of.well(this.w, key, reply.value);
    return true;
  }

  /** Ends the pass as if it had been stopped here: the step under way is not in the journal. */
  protected pause(): never {
    throw new PassEnd("paused");
  }
}
