// The checks' runner: every `@cases` row, test, property and law of the program, run as `spec-lang test` runs them,
// each with one verdict: pass, fail or blocked.

import * as rt from "../../src/runtime/index.ts";
import { judgeClaim } from "./claims.ts";
import { record, recording } from "./digest.ts";
import { CheckFailed, type End, heaviest, reason } from "./ends.ts";
import { Draw, Recursion, type Source } from "./generate.ts";
import { Calls, fromGiven, judgePlanned, judgeTrace, type Start } from "./laws.ts";
import { Rng, seedFor } from "./rng.ts";
import { type Drawing, type Mentions, type Place, Repeats, Sights } from "./seen.ts";

export type { Mentions } from "./seen.ts";

export type Status = "pass" | "fail" | "blocked";

export interface Verdict {
  readonly status: Status;
  /** Passed, or blocked by a foreign body, which only the app runs. */
  readonly green: boolean;
  /** Why it did not pass. */
  readonly why?: string;
}

// ---- the steps of a printed test ----

/** `assert cond`. */
export function assert(holds: boolean): void {
  if (!holds) throw new CheckFailed("an assert is false");
}

/** How a call ended: its value, or the refusal it was. */
type Ended = ReturnType<typeof rt.outcome<unknown>>;

/** A reply as a digest's line: the value, or `fail Name(data)`. */
function reply(type: rt.Type, got: Ended): string {
  return got.ok ? type.show(got.value) : rt.failure.show(rt.failureValue(got.failure));
}

function meets(got: Ended, want: { readonly value: unknown }): boolean {
  return got.ok && rt.equal(got.value, want.value);
}

/** Refused with that name, and with that data when some is written. */
function refused(got: Ended, name: string, data: readonly unknown[]): boolean {
  return !got.ok && got.failure.failure === name && (data.length === 0 || rt.equal(got.failure.data, data));
}

/** `subject -> value`; `type` is the subject's. */
export function gives<T>(type: rt.Type<T>, subject: () => T, want: () => T): void {
  const got = rt.outcome(subject);
  record(() => reply(type as rt.Type, got));
  if (!meets(got, { value: want() })) throw new CheckFailed(`the step gave ${rt.said(reply(type as rt.Type, got))}`);
}

/** `subject -> fail Name(data)`. */
export function fails<T>(type: rt.Type<T>, subject: () => T, name: string, data?: () => readonly unknown[]): void {
  const got = rt.outcome(subject);
  record(() => reply(type as rt.Type, got));
  if (!refused(got, name, data?.() ?? [])) {
    throw new CheckFailed(`the step gave ${rt.said(reply(type as rt.Type, got))}, not fail ${name}`);
  }
}

// ---- the program as the runner reads it ----

/** Who answers for an effect handler in the checks. */
export interface Pretend extends rt.Handler {
  /** What it was told and holds, but for what it has only written down for the test. */
  told(): readonly unknown[];
  /** Another that was told the same and holds the same, in another world, with nothing written down yet. */
  copy(world: () => never): Pretend;
}

export interface Program<W extends rt.Machine, V> {
  /** A machine at the initial world: every state's initial value, checked; fresh handlers. */
  readonly fresh: () => W;
  readonly waiting?: Waiting<W, V>;
  /** The two runs of a law over two traces, by the law's name and the number of the pair. */
  readonly pairs?: (r: Runner<W, V>, rng: Rng, law: rt.LawInfo<W>, index: number, start: Start<W, V>) => Runs<V>;
  /** The traces of a law whose tasks call the outside in which it is planned what goes wrong, each made when it is asked. */
  readonly planned?: (
    r: Runner<W, V>,
    law: rt.LawInfo<W>,
    given: Start<W, V> | undefined,
  ) => readonly (() => Planned<V>)[];
  /** Only of a program in which a value is owned. */
  readonly owners?: Owners;
  /** What the devices have changed by the time of a drawn call: of each register that can be read, every other time, any word. */
  readonly registers?: (w: W, draw: Draw) => void;
  readonly states: readonly rt.StateInfo<W>[];
  /** Every state's value now. */
  readonly value: (w: W) => V;
  /** Who answers for each handler, by its name. */
  readonly pretends: (w: W) => Record<string, Pretend>;
  readonly tests: Readonly<Record<string, Test<W>>>;
  readonly laws: readonly rt.LawInfo<W>[];
  /** Each type that can hold a value of its own type, with the variants its smallest values are. */
  readonly recursive: Readonly<Record<string, readonly string[]>>;
  /** What the draws of each property and of each law lean on, by the check's name. */
  readonly mentions: Readonly<Record<string, Mentions<W>>>;
  /** By the law's name, where every trace of it starts. */
  readonly starts?: Readonly<Record<string, Begun<W>>>;
  /** How the checks draw what they need of the types that few programs have. */
  readonly drawings?: readonly Drawing[];
}

/**
 * A state set to a value, by its qualified name; the end world of another test, behind another item put over what stands
 * there; a pretend that answers for its handler; or a change of the world so far.
 */
export type Given<W> =
  | { readonly state: string; readonly value: (w: W) => unknown }
  | { readonly test: string; readonly joins?: (w: W, end: W) => void }
  | { readonly handler: string; readonly answers: (w: W) => void }
  | { readonly change: (w: W) => unknown; readonly state?: string };

/** The world of a law's `@given`. */
export interface Begun<W> {
  readonly given: readonly Given<W>[];
  /** The tasks whose runs may be under way there: the law traces what they do. */
  readonly goesOn: readonly rt.RuleInfo<W>[];
  /** `random.seed(n)` is among the items. */
  readonly seeded?: boolean;
}

/** Which owned values a drawn call can hand on. */
export interface Owners {
  /** Those of `rules` for which `world` has every owned value that they want. */
  callable<W>(rules: readonly rt.RuleInfo<W>[], world: object): readonly rt.RuleInfo<W>[];
  /** One for each parameter of `rule` that takes one, by its place, none of them twice. */
  draw(rule: rt.RuleInfo<never>, world: object, rng: Rng): ReadonlyMap<number, unknown>;
  /** Whether somebody owns each value that the call hands on, one owner each: another run may have made it. */
  areOwned(event: rt.Event, world: object): boolean;
}

/** What the checks do with a world in which something waits or falls due. */
export interface Waiting<W extends rt.Machine, V> {
  /** The world of a run or a trace, by its name, begins; `goesOn` when it is another test's. */
  begin(w: W, seed: bigint, run: string, goesOn: boolean): void;
  /** What was still to go wrong where another run ended is to come in `w`; false where something else is. */
  takeOver(w: W, end: W): boolean;
  /** `state` was written from outside every rule. */
  placed(w: W, state: string): void;
  /** The tasks that have a run under way. */
  underWay(w: W): readonly rt.RuleInfo<W>[];
  trace(r: Runner<W, V>, rng: Rng, law: rt.LawInfo<W>, index: number, start: Start<W, V>): Traced<V>;
}

/** A trace, and why the call after its last step has no reply: the steps before it are a trace all the same. */
export interface Traced<V> {
  readonly trace: rt.Trace<V>;
  readonly stopped: End | undefined;
}

/** A trace in which it is planned what goes wrong, and the call that it began with. */
export interface Planned<V> {
  readonly traced: Traced<V>;
  readonly call: rt.Event | undefined;
}

/** What a law is judged on: a run, or two that begin in one world. */
export interface Runs<V> {
  readonly all: readonly Traced<V>[];
  /**
   * How many steps each has wherever the law is asked: on every prefix of one, and of two as far as they had come after
   * each turn.
   */
  readonly ends: readonly (readonly number[])[];
}

export interface TestParam<W> {
  readonly name: string;
  readonly type: rt.Type;
  /** Its value when a row leaves it out; `a` holds the arguments before it. */
  readonly default?: (w: W, a: readonly unknown[]) => unknown;
  /** As those of a field. */
  readonly labels?: number;
}

export interface Test<W> {
  readonly id: string;
  readonly params: readonly TestParam<W>[];
  readonly result: rt.Type;
  readonly given: readonly Given<W>[];
  readonly body: (w: W, args: readonly unknown[]) => unknown;
}

/** What a `@cases` row says its target ends with, evaluated in the world the target ran in. */
export type Expected<W> =
  | { readonly gives: (w: W) => unknown }
  | { readonly fails: string; readonly data?: (w: W) => readonly unknown[] };

export interface Check<W extends rt.Machine, V> {
  readonly name: string;
  readonly run: (r: Runner<W, V>) => Status;
}

/** Counts and the base seed, `spec-lang test`'s defaults. */
export interface Config {
  readonly seed: bigint;
  readonly runs: number;
  readonly traces: number;
  readonly steps: number;
  readonly prefix: number;
}

export const DEFAULTS: Config = { seed: 0n, runs: 100, traces: 200, steps: 40, prefix: 10 };

/**
 * Turns and calls one machine may take. The engine allows as many evaluation steps, and a turn is at least one of
 * those, so nothing it finishes is stopped here.
 */
const TURNS = 20_000_000;

// ---- running ----

/** What the end of a check that did not pass says of it; with `SPEC_CHECKS_WHY` set, where it was goes to standard error. */
export function verdictOf(e: unknown): Verdict {
  if (process.env.SPEC_CHECKS_WHY) console.error(e);
  if (e instanceof rt.Blocked) return { status: "blocked", green: e.code === "B-FOREIGN", why: e.message };
  return { status: "fail", green: false, why: reason(e) };
}

/** How often there are as many traces again, as long as a rule was called in vain. */
const ROUNDS = 4;

/** `run` for each number below `count`: throws the end that speaks for them all, when one did not pass. */
function decide(count: number, run: (i: number) => void): Status {
  const worst = heaviest(count, (i) => {
    try {
      run(i);
    } catch (end) {
      return { end };
    }
    return undefined;
  });
  if (worst !== undefined) throw worst.end;
  return "pass";
}

/** The world a test with nothing given to it ended in, for the tests that start there. */
type EndWorld<W> = { readonly world: W } | { readonly halt: unknown };

/** A test another starts from did not pass. */
class ParentFailed extends rt.Blocked {
  constructor(parent: string, halt: unknown) {
    const foreign = halt instanceof rt.Blocked && halt.code === "B-FOREIGN";
    super(foreign ? "B-FOREIGN" : "F-BLOCKED", `blocked by ${parent}`);
  }
}

/** Whether two of the same handler go on alike. */
function alike(a: Pretend, b: Pretend): boolean {
  return a.constructor === b.constructor && rt.equal(a.told(), b.told());
}

export class Runner<W extends rt.Machine, V> {
  readonly recursion: Recursion;
  readonly repeats: Repeats;
  /** Of the tests a `@given` names. */
  private readonly ends = new Map<string, EndWorld<W>>();
  /** Of the properties and the laws that drew something. */
  private readonly sources = new Map<string, Source>();
  private readonly running: string[] = [];
  /** As every run begins. */
  private beginning: W | undefined;

  constructor(
    readonly program: Program<W, V>,
    readonly config: Config = DEFAULTS,
  ) {
    this.recursion = new Recursion(program.recursive);
    this.repeats = new Repeats(program.drawings ?? []);
  }

  /** One check's verdict: a stop nothing else caught is a verdict too, never the end of the run. */
  verdict(check: Check<W, V>): Verdict {
    try {
      return { status: check.run(this), green: true };
    } catch (e) {
      return verdictOf(e);
    }
  }

  /** A machine at the initial world, with every turn left. */
  fresh(): W {
    rt.limitTurns(TURNS);
    return this.program.fresh();
  }

  /** Sets every state to its value in `world`. */
  enter(w: W, world: V): void {
    for (const s of this.program.states) s.set(w, (world as Record<string, unknown>)[s.prop]);
  }

  /** Every state's value in `world`, at the type the state has. */
  places(world: V): Place[] {
    const states = this.program.states.filter((s) => !s.ledger);
    return states.map((s) => [s.type, (world as Record<string, unknown>)[s.prop], s.labels]);
  }

  /** Draws for the property or the law `id`, with the values `there` in reach. */
  draw(rng: Rng, id: string, there?: Sights): Draw {
    let source = this.sources.get(id);
    if (source === undefined) {
      source = this.source(id);
      this.sources.set(id, source);
    }
    return new Draw(rng, source, there);
  }

  private source(id: string): Source {
    const mentions = this.program.mentions[id];
    if (mentions === undefined) throw new Error(`no mentions of ${id}`);
    const { recursion, repeats } = this;
    const constants = rt.lazy(() => this.seen(mentions.consts(this.fresh())));
    return { recursion, mentions, constants, repeats };
  }

  /** The values at these places and in them. */
  seen(places: readonly Place[]): Sights {
    return new Sights(this.repeats, places);
  }

  /** The lines that say a world. */
  recordWorld(world: V): void {
    for (const s of this.program.states) {
      if (s.ledger) continue;
      record(() => `${s.name} = ${s.type.show((world as Record<string, unknown>)[s.prop])}`);
    }
  }

  // ---- `@cases` rows ----

  /** A row of a `fn`: a fresh world, the arguments, one call. */
  fnCase(fn: rt.FnInfo<W>, args: (w: W) => readonly unknown[], expected: Expected<W>): Status {
    const w = this.fresh();
    const given = args(w);
    return this.row(
      fn.result,
      rt.outcome(() => fn.call(w, given)),
      w,
      expected,
    );
  }

  /** A row of a test: its `@given` world, the arguments in it, then one run. */
  testCase(id: string, args: (w: W) => readonly unknown[], expected: Expected<W>): Status {
    const test = this.testNamed(id);
    const w = this.given(test.given, id);
    const given = args(w);
    return this.row(
      test.result,
      rt.outcome(() => this.runIn(w, test, given)),
      w,
      expected,
    );
  }

  private row(type: rt.Type, got: Ended, w: W, expected: Expected<W>): Status {
    record(() => reply(type, got));
    const holds =
      "gives" in expected
        ? meets(got, { value: expected.gives(w) })
        : refused(got, expected.fails, expected.data?.(w) ?? []);
    if (!holds) throw new CheckFailed(`the case gave ${rt.said(reply(type, got))}`);
    return "pass";
  }

  // ---- tests ----

  test(id: string): Status {
    const test = this.testNamed(id);
    this.runIn(this.given(test.given, id), test, []);
    return "pass";
  }

  /** `runs` runs with generated arguments. */
  property(id: string): Status {
    const test = this.testNamed(id);
    return decide(this.config.runs, (run) => {
      const args = this.drawn(id, test.params, run);
      this.runIn(this.given(test.given, id), test, args);
    });
  }

  /** The arguments of run number `run` of the property or the law `id`. */
  drawn(id: string, params: readonly Pick<rt.ParamInfo, "type" | "labels">[], run: number): readonly unknown[] {
    this.fresh();
    const draw = this.draw(new Rng(seedFor(this.config.seed, id, run)), id);
    return params.map((p) => draw.at(p.type, p.labels));
  }

  law(id: string): Status {
    const law = this.lawNamed(id);
    if (law.trace !== undefined) {
      const begun = this.program.starts?.[id];
      const start = begun && fromGiven(this, law, begun);
      const planned = this.program.planned?.(this, law, start) ?? [];
      const { traces } = this.config;
      const calls = new Calls(law.traced);
      const drawn = (i: number) => judgeTrace(this, law, i, start, calls);
      const all = traces + planned.length;
      decide(all, (i) => {
        const follow = planned[i - traces];
        if (follow === undefined) drawn(i);
        else judgePlanned(this, law, i, follow(), calls);
      });
      // Where every call of a rule was refused, the law was not asked what it is for. The digest has none of what comes now.
      for (let round = 0; round < ROUNDS && calls.inVain(); round++) {
        recording(undefined, () => decide(traces, (i) => drawn(all + traces * round + i)));
      }
      return "pass";
    }
    // Without a parameter there is one way to ask it.
    return decide(law.params.length === 0 ? 1 : this.config.runs, (run) => judgeClaim(this, law, run));
  }

  lawNamed(id: string): rt.LawInfo<W> {
    const law = this.program.laws.find((l) => l.id === id);
    if (law === undefined) throw new Error(`no law ${id}`);
    return law;
  }

  private testNamed(id: string): Test<W> {
    const test = this.program.tests[id];
    if (test === undefined) throw new Error(`no test ${id}`);
    return test;
  }

  /** One run of a test in the world `w` is at: its parameters bound as a call binds them, then its body. */
  private runIn(w: W, test: Test<W>, given: readonly unknown[]): unknown {
    if (this.program.waiting !== undefined) {
      const shown = test.params.map((p, i) => (given[i] === undefined ? "_" : p.type.show(given[i])));
      const goesOn = test.given.some((g) => "test" in g && g.joins === undefined);
      this.program.waiting.begin(w, this.config.seed, `${test.id}(${shown.join(", ")})`, goesOn);
    }
    const args: unknown[] = [];
    for (const [i, p] of test.params.entries()) args.push(given[i] === undefined ? p.default?.(w, args) : given[i]);
    for (const [i, p] of test.params.entries()) rt.check(p.type, args[i], `argument \`${p.name}\``);
    for (const [i, p] of test.params.entries()) record(() => `${p.name} = ${p.type.show(args[i])}`);
    const got = rt.outcome(() => test.body(w, args));
    this.recordWorld(this.program.value(w));
    if (!got.ok) throw got.failure;
    return got.value;
  }

  /** A fresh world, then each item of a `@given` in order: that of the test `of`, or of a law. */
  given(items: readonly Given<W>[], of?: string): W {
    const w = this.fresh();
    const own: string[] = [];
    for (const g of items) {
      if (!("answers" in g)) continue;
      g.answers(w);
      own.push(g.handler);
    }
    for (const g of items) {
      if ("answers" in g) continue;
      if ("test" in g) {
        const [end, joins] = [this.startOf(g.test, of), g.joins];
        const agree = this.takeOver(w, end, own) && (joins === undefined || rt.outcome(() => joins(w, end)).ok);
        if (!agree) rt.stop("E-WORLD", `\`${g.test}\` and an item of the \`@given\` before it leave different worlds`);
        if (joins === undefined) {
          // All of it but what the handlers keep: that is there.
          const { fx } = w.save() as { readonly fx: unknown };
          w.restore({ ...(end.save() as object), fx });
        }
      } else if ("change" in g) {
        g.change(w);
        if (g.state !== undefined) this.program.waiting?.placed(w, g.state);
      } else {
        const state = this.program.states.find((s) => s.name === g.state);
        state?.set(w, rt.check(state.type, g.value(w), "this `@given` value"));
        this.program.waiting?.placed(w, g.state);
      }
    }
    return w;
  }

  /** The world in which the test `id` ended, from which the test `of`, or a law, starts. */
  private startOf(id: string, of: string | undefined): W {
    if (this.running.includes(id) || id === of) rt.stop("E-TYPE-MISMATCH", "`@given` tests form a cycle");
    if (of !== undefined) this.running.push(of);
    const end = this.endOf(id);
    if (of !== undefined) this.running.pop();
    if ("halt" in end) throw new ParentFailed(id, end.halt);
    return end.world;
  }

  /**
   * The handlers of `w` are as they were where another run ended, and what was still to go wrong is, but for the handlers
   * `own`, whose pretends a `@given` names. False where something was told here too and says otherwise.
   */
  takeOver(w: W, end: W, own: readonly string[] = []): boolean {
    const [stands, left] = [this.program.pretends(w), this.program.pretends(end)];
    this.beginning ??= this.program.fresh();
    for (const [name, first] of Object.entries(this.program.pretends(this.beginning))) {
      const [here, there] = [stands[name], left[name]];
      if (here === undefined || there === undefined || own.includes(name)) continue;
      if (alike(there, first) || alike(there, here)) continue;
      if (!alike(here, first)) return false;
      stands[name] = there.copy((() => w) as () => never);
    }
    return this.program.waiting?.takeOver(w, end) ?? true;
  }

  /** How a test another starts from ended, run once; it records no lines. */
  private endOf(id: string): EndWorld<W> {
    const known = this.ends.get(id);
    if (known !== undefined) return known;
    let end: EndWorld<W>;
    try {
      const test = this.testNamed(id);
      const w = this.given(test.given, id);
      recording(undefined, () => this.runIn(w, test, []));
      end = { world: w };
    } catch (e) {
      end = { halt: e };
    }
    this.ends.set(id, end);
    return end;
  }
}
