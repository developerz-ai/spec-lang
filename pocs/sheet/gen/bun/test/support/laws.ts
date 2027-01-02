// A law over random traces. An odd trace starts from a random world the laws allow; an even one from the initial world
// after a few calls. Then come random calls of the rules the law traces, then sets of the law's other parameters. The law
// must hold of every prefix with each.

import * as rt from "../../src/runtime/index.ts";
import type { Begun, Planned, Runner, Runs, Traced } from "./checks.ts";
import { Close } from "./close.ts";
import { record } from "./digest.ts";
import { CheckFailed, type End, heaviest } from "./ends.ts";
import { Rng, seedFor } from "./rng.ts";
import type { Place } from "./seen.ts";

/** Tries to draw one world the laws allow. */
const WORLDS = 200;

/** With how many sets of its other parameters a law is asked. */
const SETS = 8;

/** A trace that has so many steps gets no further choice. */
export const LONG = 2000;

/** The law is false of a trace. */
class LawFalse extends CheckFailed {}

/** What came of the calls in the traces of a law that count, by their rule. */
export class Calls {
  private readonly accepted = new Set<unknown>();
  private readonly refused = new Set<unknown>();

  constructor(private readonly traced: readonly unknown[]) {}

  add({ event, reply }: rt.Step<unknown>): void {
    (reply.kind === "Ok" ? this.accepted : this.refused).add(event.rule);
  }

  /** Whether every call of some rule that the law traces was refused. */
  inVain(): boolean {
    return this.traced.some((rule) => this.refused.has(rule) && !this.accepted.has(rule));
  }
}

/** Where a trace starts. */
export type Start<W, V> =
  /** The initial world. */
  | { readonly from: "beginning" }
  /** The same, and the calls of the law's start rules that lead on from it. */
  | { readonly from: "calls" }
  /** A world that the laws allow, and the parameters, if any, with which the law itself stops on it. */
  | { readonly from: "drawn"; readonly world: V; readonly brokeWith: Others | undefined }
  /** The world of the law's `@given`: one for each trace. `seeded`: a `random.seed(n)` in it holds for all of them. */
  | { readonly from: "given"; readonly begin: () => W; readonly seeded: boolean };

const CALLS = { from: "calls" } as const;

/** The law on its trace number `index`: throws what breaks it, or what stopped the trace. */
export function judgeTrace<W extends rt.Machine, V>(
  r: Runner<W, V>,
  law: rt.LawInfo<W>,
  index: number,
  given: Start<W, V> | undefined,
  calls: Calls,
): void {
  const rng = new Rng(seedFor(r.config.seed, law.id, index));
  const start = given ?? (index % 2 === 1 ? lawfulWorld(r, rng, law) : undefined) ?? CALLS;
  const pair = law.beside === undefined ? undefined : r.program.pairs?.(r, rng, law, index, start);
  const runs =
    pair ?? onEachPrefix(r.program.waiting?.trace(r, rng, law, index, start) ?? traceFrom(r, rng, law, index, start));
  const { trace } = runs.all[0] as Traced<V>;
  const broken = start.from === "drawn" ? start.brokeWith : undefined;
  judge(r, law, runs, broken ? [broken] : drawSets(r, rng, law, trace), start.from === "drawn", calls);
}

/** The law on a trace in which it is planned what goes wrong, the one with this number. */
export function judgePlanned<W extends rt.Machine, V>(
  r: Runner<W, V>,
  law: rt.LawInfo<W>,
  index: number,
  { traced, call }: Planned<V>,
  calls: Calls,
): void {
  // Not from the seed of the scene, which drew the arguments of the call: these would be the same again.
  const rng = new Rng(seedFor(r.config.seed, `${law.id}#asked`, index));
  const sets = drawSets(r, rng, law, traced.trace);
  const first = call && sets[0] && withArguments(sets[0], call);
  judge(r, law, onEachPrefix(traced), first ? sets.with(0, first) : sets, false, calls);
}

/** `drawn`: they start in a world that was drawn before the sets were. */
function judge<W extends rt.Machine, V>(
  r: Runner<W, V>,
  law: rt.LawInfo<W>,
  { all, ends }: Runs<V>,
  sets: readonly Others[],
  drawn: boolean,
  calls: Calls,
): void {
  for (const { trace } of all) {
    for (const s of trace.steps) record(() => stepType.show(s));
    r.recordWorld(trace.states.at(-1) as V);
  }
  for (const [p, v] of sets.flat()) record(() => `${p.name} = ${p.type.show(v)}`);

  const broke = sets.map((others) => shortestBreak(r, law, { all, ends }, others));
  // The start was drawn before the other parameters. Where one set of them refutes a law that is assumed there, that
  // world was never allowed, and nothing that came of it counts.
  const refuted = broke.some((b) => b?.at === 0 && b.end instanceof LawFalse);
  if (drawn && refuted && law.startsUnder.includes(law.id)) return;
  const worst = heaviest(broke.length, (i) => (isOpen(broke[i]) ? undefined : broke[i]));
  if (worst !== undefined) throw worst.end;
  for (const step of all.flatMap((run) => run.trace.steps)) calls.add(step);
  // Of a trace that stopped nothing more is known.
  const stopped = all.find((run) => run.stopped !== undefined)?.stopped;
  if (stopped !== undefined) throw stopped.end;
  // It is not broken, and nobody can say that it holds.
  const open = broke.find(isOpen);
  if (open !== undefined) throw new rt.Blocked("F-BLOCKED", `${law.id}: ${(open.end as rt.Open).message}`);
}

function isOpen(broke: End | undefined): boolean {
  return broke?.end instanceof rt.Open;
}

/** A trace, asked about on every prefix. */
function onEachPrefix<V>(run: Traced<V>): Runs<V> {
  return { all: [run], ends: Array.from({ length: run.trace.steps.length + 1 }, (_, at) => [at]) };
}

const stepType = new rt.StepType(rt.anyType);

/** The law's parameters but its traces, each with its value. */
type Others = readonly (readonly [rt.ParamInfo, unknown])[];

function besidesTraces<W extends rt.Machine>(law: rt.LawInfo<W>): readonly rt.ParamInfo[] {
  return law.params.filter((_, i) => i !== law.trace && i !== law.beside);
}

/** With how many sets a law is asked. Without other parameters there is one way to ask. */
function setsOf<W extends rt.Machine>(law: rt.LawInfo<W>): number {
  return besidesTraces(law).length === 0 ? 1 : SETS;
}

/** Those a law is asked with of a trace. */
function drawSets<W extends rt.Machine, V>(
  r: Runner<W, V>,
  rng: Rng,
  law: rt.LawInfo<W>,
  trace: rt.Trace<V>,
): readonly Others[] {
  return Array.from({ length: setsOf(law) }, () => drawOthers(r, rng, law, law.id, trace));
}

/** The set with the arguments of a call in it, each for the first parameter that is left and that it is a value of. */
function withArguments(others: Others, { rule, args }: rt.Event): Others {
  const left = args.map((value, i) => ({ value, type: rule.params[i]?.type ?? rt.anyType }));
  return others.map(([p, drawn]) => {
    const at = left.findIndex(({ value, type }) => isOne(p.type, value, type));
    return [p, at < 0 ? drawn : left.splice(at, 1)[0]?.value] as const;
  });
}

/** Whether `v`, a value of the type `from`, is one of `type` too. */
function isOne(type: rt.Type, v: unknown, from: rt.Type): boolean {
  if (!isAlike(type.bare(), v, from.bare())) return false;
  try {
    return type.conform(v) === undefined;
  } catch {
    return false;
  }
}

/** The same but for what the types claim. Of two that differ only what is empty is one of both. */
function isAlike(type: rt.Type, v: unknown, from: rt.Type): boolean {
  if (type.key === from.key) return true;
  const each = (to: rt.Type, xs: readonly unknown[], of: rt.Type) => xs.every((x) => isAlike(to.bare(), x, of.bare()));
  if (type instanceof rt.OptionType && from instanceof rt.OptionType) {
    const option = v as rt.Option<unknown>;
    return option.kind === "none" || each(type.of, [option.value], from.of);
  }
  if (type instanceof rt.ListType && from instanceof rt.ListType) return each(type.of, v as unknown[], from.of);
  if (type instanceof rt.SetType && from instanceof rt.SetType) {
    return each(type.of, (v as rt.OrdSet<unknown>).list(), from.of);
  }
  if (type instanceof rt.MapType && from instanceof rt.MapType) {
    const map = v as rt.OrdMap<unknown, unknown>;
    return each(type.keys, map.keys(), from.keys) && each(type.values, map.values(), from.values);
  }
  if (type instanceof rt.TupleType && from instanceof rt.TupleType && type.items.length === from.items.length) {
    return type.items.every((t, i) => each(t, [(v as unknown[])[i]], from.items[i] ?? rt.anyType));
  }
  return false;
}

/**
 * One set, drawn with one world of the trace in reach and the call that led there, for the law `id` that is checked: also
 * where `law` only narrows its starts.
 */
function drawOthers<W extends rt.Machine, V>(
  r: Runner<W, V>,
  rng: Rng,
  law: rt.LawInfo<W>,
  id: string,
  trace: rt.Trace<V>,
): Others {
  const params = besidesTraces(law);
  if (params.length === 0) return [];
  const at = rng.below(trace.states.length);
  const call = trace.steps[at - 1]?.event;
  const args = call ? call.rule.params.map((p, i) => ({ ...p, value: call.args[i] })) : [];
  const places = args.filter((a) => !a.unseen).map((a): Place => [a.type, a.value, a.labels]);
  const draw = r.draw(rng, id, r.seen([...places, ...r.places(trace.states[at] as V)]));
  return params.map((p) => [p, draw.at(p.type, p.labels)] as const);
}

/** Why the law does not hold of its traces, in a fresh machine: that it is false, or what it stopped with. */
function ask<W extends rt.Machine, V>(
  r: Runner<W, V>,
  law: rt.LawInfo<W>,
  traces: readonly rt.Trace<V>[],
  others: Others,
): End | undefined {
  try {
    const values = others.map(([, v]) => v as unknown);
    const [first, second] = traces;
    const one = law.trace === undefined ? values : values.toSpliced(law.trace, 0, first);
    const args = law.beside === undefined ? one : one.toSpliced(law.beside, 0, second);
    if (law.body(r.fresh(), args)) return undefined;
    const steps = traces.map((trace) => trace.steps.length).join(" and ");
    return { end: new LawFalse(`${law.id} is false of a trace of ${steps} steps`) };
  } catch (e) {
    return { end: e };
  }
}

/** What breaks the law at its place number `at`; 0 is the start. */
interface Break extends End {
  readonly at: number;
}

/** The law at every place, the start included. Of those that break it the heaviest, then the first. */
function shortestBreak<W extends rt.Machine, V>(
  r: Runner<W, V>,
  law: rt.LawInfo<W>,
  { all, ends }: Runs<V>,
  others: Others,
): Break | undefined {
  const whole = all.map((run) => run.trace);
  // What comes after a prefix was not watched, and such traces are drawn short and long.
  if (law.ahead) {
    const broke = ask(r, law, whole, others);
    return broke && { ...broke, at: ends.length - 1 };
  }
  if (law.wholeDecides && ask(r, law, whole, others) === undefined) return undefined;
  return heaviest(ends.length, (at) => {
    const prefixes = whole.map(({ steps, states }, i) => {
      const n = ends[at]?.[i] ?? 0;
      return { steps: steps.slice(0, n), states: states.slice(0, n + 1) };
    });
    const broke = ask(r, law, prefixes, others);
    return broke && { ...broke, at };
  });
}

/**
 * A world drawn from the states' declared types on which none of the laws the starts are under is false. Only a clean
 * `false` says no: where the law itself stops, it is judged on that world with those parameters.
 */
function lawfulWorld<W extends rt.Machine, V>(r: Runner<W, V>, rng: Rng, law: rt.LawInfo<W>): Start<W, V> | undefined {
  const initial = r.seen(r.places(r.program.value(r.fresh())));
  for (let i = 0; i < WORLDS; i++) {
    const own = new Rng(rng.next());
    const w = r.fresh();
    const draw = r.draw(own, law.id, initial);
    // `w` is the initial world: from the second attempt on some states stay as they are there.
    for (const s of r.program.states) {
      // Nobody owns anything in a world that no call has led to.
      if (!s.ledger && (i === 0 || !draw.keeps())) s.set(w, draw.at(s.type, s.labels));
    }
    const world = r.program.value(w);
    const said = admits(r, own, law, world);
    if (!("no" in said)) return { from: "drawn", world, brokeWith: said.brokeWith };
  }
  return undefined;
}

/**
 * What the laws that narrow the starts of `law` say of a world: the name of one that is false of it, or the parameters, if
 * any, with which `law` itself stops on it.
 */
function admits<W extends rt.Machine, V>(
  r: Runner<W, V>,
  rng: Rng,
  law: rt.LawInfo<W>,
  world: V,
): { readonly no: string } | { readonly brokeWith: Others | undefined } {
  const alone = rt.still(world);
  let brokeWith: Others | undefined;
  for (const id of law.startsUnder) {
    const under = r.lawNamed(id);
    for (let set = 0; set < setsOf(under); set++) {
      const others = drawn(() => drawOthers(r, rng, under, law.id, alone), under === law);
      if (others === undefined) break;
      const broke = ask(r, under, [alone], others);
      if (broke?.end instanceof LawFalse) return { no: id };
      if (broke !== undefined && !isOpen(broke) && under === law) brokeWith ??= others;
    }
  }
  return { brokeWith };
}

/** `undefined` where another law has a parameter no value is drawn of: it is red by its own check, and says nothing here. */
function drawn(draw: () => Others, isOwn: boolean): Others | undefined {
  try {
    return draw();
  } catch (e) {
    if (isOwn) throw e;
    return undefined;
  }
}

/** The start in the world of a law's `@given`, which is built once and asked whether a trace may start there. */
export function fromGiven<W extends rt.Machine, V>(
  r: Runner<W, V>,
  law: rt.LawInfo<W>,
  { given, goesOn, seeded = false }: Begun<W>,
): Start<W, V> {
  const built = r.given(given);
  const said = admits(r, new Rng(0n), law, r.program.value(built));
  if ("no" in said) rt.stop("E-WORLD", `law ${said.no} is false of the world this \`@given\` makes`);
  const strange = r.program.waiting?.underWay(built).find((task) => !goesOn.includes(task));
  if (strange !== undefined) rt.stop("E-OPEN", `${strange.id} waits in this world, and ${law.id} does not trace it`);
  const saved = built.save();
  const begin = () => {
    const w = r.fresh();
    r.takeOver(w, built);
    w.restore(saved);
    return w;
  };
  return { from: "given", begin, seeded };
}

/** Where a trace of a program starts in which nothing waits. */
export function startOf<W extends rt.Machine, V>(r: Runner<W, V>, rng: Rng, law: rt.LawInfo<W>, start: Start<W, V>): W {
  if (start.from === "given") return start.begin();
  const w = r.fresh();
  if (start.from === "drawn") {
    r.enter(w, start.world);
    return w;
  }
  if (start.from === "beginning") return w;
  const calls = rng.below(r.config.prefix + 1);
  for (let i = 0; i < calls; i++) {
    const event = randomEvent(r, w, rng, law, law.start);
    // Where every rule of the modules reaches a foreign body, only the initial world is known to be reached.
    if (event === undefined) break;
    made(event, () => reply(w, event));
  }
  return w;
}

/** How many choices a trace has at most: what a law asks of the time after a trace is asked of a short one too. */
export function stepsOf<W extends rt.Machine, V>(r: Runner<W, V>, rng: Rng, law: rt.LawInfo<W>): number {
  return law.ahead ? rng.below(r.config.steps + 1) : r.config.steps;
}

/** What comes after a trace of a program in which nothing waits. */
const NOTHING: rt.Tail<never> = { states: [], rest: true, end: 0n };

/** A trace of a program in which nothing waits. */
function traceFrom<W extends rt.Machine, V>(
  r: Runner<W, V>,
  rng: Rng,
  law: rt.LawInfo<W>,
  index: number,
  start: Start<W, V>,
): Traced<V> {
  const w = startOf(r, rng, law, start);
  const states: V[] = [r.program.value(w)];
  const steps: rt.Step<V>[] = [];
  const most = stepsOf(r, rng, law);
  const close = Close.draw(rng, law, index);
  for (let i = most; i > 0 && steps.length < LONG; i--) {
    const before = states.at(-1) as V;
    const event = randomEvent(r, w, rng, law, close?.rules ?? law.traced, close);
    if (event === undefined) break;
    let replied: rt.Reply | undefined;
    try {
      replied = made(event, () => reply(w, event));
    } catch (e) {
      return { trace: { steps, states }, stopped: { end: e } };
    }
    if (replied === undefined) continue;
    const after = r.program.value(w);
    steps.push({ event, reply: replied, before, after, at: 0n });
    states.push(after);
  }
  return { trace: { steps, states, tail: NOTHING }, stopped: undefined };
}

/** Those of `rules` that a trace can call in the world `w`. */
export function callable<W extends rt.Machine, V>(
  r: Runner<W, V>,
  w: W,
  rules: readonly rt.RuleInfo<W>[],
): readonly rt.RuleInfo<W>[] {
  return r.program.owners?.callable(rules, r.program.value(w) as object) ?? rules;
}

/**
 * A random call of one of those, its arguments drawn with the world it is made in in reach; none where none can be. In a
 * `close` trace it is about what this one is about.
 */
export function randomEvent<W extends rt.Machine, V>(
  r: Runner<W, V>,
  w: W,
  rng: Rng,
  law: rt.LawInfo<W>,
  rules: readonly rt.RuleInfo<W>[],
  close?: Close<W>,
): rt.Event | undefined {
  const rule = rng.pick(callable(r, w, rules)) as rt.RuleInfo<never> | undefined;
  if (rule === undefined) return undefined;
  const world = r.program.value(w);
  const owned = r.program.owners?.draw(rule, world as object, rng);
  close?.looks(world, rng);
  const draw = r.draw(rng, law.id, r.seen(r.places(world)));
  const args = rule.params.map((p, i) => {
    if (owned?.has(i)) return owned.get(i);
    const about = close?.argument(rule, i, draw);
    return about === undefined ? draw.at(p.type, p.labels) : about.value;
  });
  r.program.registers?.(w, r.draw(rng, law.id, r.seen(r.places(world))));
  return { rule, args };
}

/** What a drawn call came to. Whoever draws one is its caller, and does not make one that the rule's own `@pre` rules out. */
export function made<T>(event: rt.Event, call: () => T): T | undefined {
  try {
    return call();
  } catch (e) {
    if (e instanceof rt.Stop && e.code === "E-CLAIM-PRE" && e.of === event.rule.id) return undefined;
    throw e;
  }
}

function reply<W extends rt.Machine>(w: W, event: rt.Event): rt.Reply {
  return rt.reply(event.rule as unknown as rt.RuleInfo<W>, w, event.args);
}
