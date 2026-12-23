// A law over random traces. An odd trace starts from a random world the laws allow; an even one from the initial world
// after a few calls. Then come random calls of the rules the law traces, then sets of the law's other parameters. The law
// must hold of every prefix with each.

import * as rt from "../../src/runtime/index.ts";
import type { Runner, Runs, Traced } from "./checks.ts";
import { record } from "./digest.ts";
import { CheckFailed, type End, heaviest } from "./ends.ts";
import { Exhausted } from "./generate.ts";
import { Rng, seedFor } from "./rng.ts";
import type { Place } from "./seen.ts";

/** Tries to draw one world the laws allow. */
const WORLDS = 200;

/** With how many sets of its other parameters a law is asked. */
const SETS = 8;

/** The law is false of a trace. */
class LawFalse extends CheckFailed {}

/** The law on its trace number `index`: throws what breaks it, or what stopped the trace. */
export function judgeTrace<W extends rt.Machine, V>(r: Runner<W, V>, law: rt.LawInfo<W>, index: number): void {
  const rng = new Rng(seedFor(r.config.seed, law.id, index));
  const start = index % 2 === 1 ? lawfulWorld(r, rng, law) : undefined;
  const runs = law.beside === undefined ? undefined : r.program.pairs?.(r, rng, law, index, start?.world);
  const { all, ends } = runs ?? oneRun(r, rng, law, index, start?.world);
  const sets = start?.brokeWith
    ? [start.brokeWith]
    : Array.from({ length: setsOf(law) }, () => drawOthers(r, rng, law, law.id, (all[0] as Traced<V>).trace));

  for (const { trace } of all) {
    for (const s of trace.steps) record(() => stepType.show(s));
    r.recordWorld(trace.states.at(-1) as V);
  }
  for (const [p, v] of sets.flat()) record(() => `${p.name} = ${p.type.show(v)}`);

  const broke = sets.map((others) => shortestBreak(r, law, { all, ends }, others));
  // The start was drawn before the other parameters. Where one set of them refutes a law that is assumed there, that
  // world was never allowed, and nothing that came of it counts.
  const refuted = broke.some((b) => b?.at === 0 && b.end instanceof LawFalse);
  if (start !== undefined && refuted && law.startsUnder.includes(law.id)) return;
  const worst = heaviest(broke.length, (i) => broke[i]);
  if (worst !== undefined) throw worst.end;
  // Of a trace that stopped nothing more is known.
  const stopped = all.find((run) => run.stopped !== undefined)?.stopped;
  if (stopped !== undefined) throw stopped.end;
}

/** A trace, asked about on every prefix. */
function oneRun<W extends rt.Machine, V>(
  r: Runner<W, V>,
  rng: Rng,
  law: rt.LawInfo<W>,
  index: number,
  start: V | undefined,
): Runs<V> {
  const run = r.program.waiting?.trace(r, rng, law, index, start) ?? traceFrom(r, rng, law, start);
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
function lawfulWorld<W extends rt.Machine, V>(
  r: Runner<W, V>,
  rng: Rng,
  law: rt.LawInfo<W>,
): { readonly world: V; readonly brokeWith: Others | undefined } | undefined {
  const initial = r.seen(r.places(r.program.value(r.fresh())));
  worlds: for (let i = 0; i < WORLDS; i++) {
    const own = new Rng(rng.next());
    const w = r.fresh();
    const draw = r.draw(own, law.id, initial);
    // `w` is the initial world: from the second attempt on some states stay as they are there.
    for (const s of r.program.states) if (i === 0 || !draw.keeps()) s.set(w, draw.at(s.type, s.labels));
    const world = r.program.value(w);
    let brokeWith: Others | undefined;
    for (const id of law.startsUnder) {
      const under = r.lawNamed(id);
      const alone = rt.still(world);
      for (let set = 0; set < setsOf(under); set++) {
        const others = drawOthers(r, own, under, law.id, alone);
        const broke = ask(r, under, [alone], others);
        if (broke?.end instanceof LawFalse) continue worlds;
        if (broke !== undefined && under === law) brokeWith ??= others;
      }
    }
    return { world, brokeWith };
  }
  return undefined;
}

/** Where a trace of a program starts in which nothing waits: in `start`, or where random calls of its start rules lead. */
export function startOf<W extends rt.Machine, V>(
  r: Runner<W, V>,
  rng: Rng,
  law: rt.LawInfo<W>,
  start: V | undefined,
): W {
  const w = r.fresh();
  if (start !== undefined) {
    r.enter(w, start);
    return w;
  }
  const calls = rng.below(r.config.prefix + 1);
  // Where every rule of the modules reaches a foreign body, only the initial world is known to be reached.
  for (let i = 0; i < calls && law.start.length > 0; i++) reply(w, randomEvent(r, w, rng, law, law.start));
  return w;
}

/** A trace of a program in which nothing waits. */
function traceFrom<W extends rt.Machine, V>(
  r: Runner<W, V>,
  rng: Rng,
  law: rt.LawInfo<W>,
  start: V | undefined,
): Traced<V> {
  const w = startOf(r, rng, law, start);
  const states: V[] = [r.program.value(w)];
  const steps: rt.Step<V>[] = [];
  for (let i = 0; i < r.config.steps; i++) {
    const before = states[i] as V;
    const event = randomEvent(r, w, rng, law, law.traced);
    let replied: rt.Reply;
    try {
      replied = reply(w, event);
    } catch (e) {
      return { trace: { steps, states }, stopped: { end: e } };
    }
    const after = r.program.value(w);
    steps.push({ event, reply: replied, before, after, at: 0n });
    states.push(after);
  }
  return { trace: { steps, states }, stopped: undefined };
}

/** A random call of one of the rules, its arguments drawn with the world it is made in in reach. */
export function randomEvent<W extends rt.Machine, V>(
  r: Runner<W, V>,
  w: W,
  rng: Rng,
  law: rt.LawInfo<W>,
  rules: readonly rt.RuleInfo<W>[],
): rt.Event {
  const rule = rng.pick(rules);
  if (rule === undefined) throw new Exhausted("a trace with no rules");
  const draw = r.draw(rng, law.id, r.seen(r.places(r.program.value(w))));
  return { rule: rule as rt.RuleInfo<never>, args: rule.params.map((p) => draw.at(p.type, p.labels)) };
}

function reply<W extends rt.Machine>(w: W, event: rt.Event): rt.Reply {
  return rt.reply(event.rule as unknown as rt.RuleInfo<W>, w, event.args);
}
