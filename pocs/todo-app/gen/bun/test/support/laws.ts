// A law over random traces. An odd trace starts from a random world the laws allow; an even one from the initial world
// after a few calls. Then come random calls of the rules the law traces, then sets of the law's other parameters. The law
// must hold of every prefix with each.

import * as rt from "../../src/runtime/index.ts";
import type { Runner } from "./checks.ts";
import { record } from "./digest.ts";
import { CheckFailed, type End, heaviest } from "./ends.ts";
import { Draw, Exhausted } from "./generate.ts";
import { Rng, seedFor } from "./rng.ts";
import { type Mentions, type Place, Seen } from "./seen.ts";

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
  const { trace, stopped } = traceFrom(r, rng, law, start?.world);
  const mentions = r.mentions(law.id);
  const sets = start?.brokeWith
    ? [start.brokeWith]
    : Array.from({ length: setsOf(law) }, () => drawOthers(r, rng, law, mentions, trace));

  for (const s of trace.steps) record(() => stepType.show(s));
  r.recordWorld(trace.states.at(-1) as V);
  for (const [p, v] of sets.flat()) record(() => `${p.name} = ${p.type.show(v)}`);

  const broke = sets.map((others) => shortestBreak(r, law, trace, others));
  // The start was drawn before the other parameters. Where one set of them refutes a law that is assumed there, that
  // world was never allowed, and nothing that came of it counts.
  const refuted = broke.some((b) => b?.at === 0 && b.end instanceof LawFalse);
  if (start !== undefined && refuted && law.startsUnder.includes(law.id)) return;
  const worst = heaviest(broke.length, (i) => broke[i]);
  if (worst !== undefined) throw worst.end;
  // Of a trace that stopped nothing more is known.
  if (stopped !== undefined) throw stopped.end;
}

const stepType = new rt.StepType(rt.anyType);

/** The law's parameters but the trace, each with its value. */
type Others = readonly (readonly [rt.ParamInfo, unknown])[];

/** With how many sets a law is asked. Without other parameters there is one way to ask. */
function setsOf<W extends rt.Machine>(law: rt.LawInfo<W>): number {
  return law.params.length === 1 ? 1 : SETS;
}

/**
 * One set, drawn with one world of the trace in reach and the call that led there. `mentions` are those of the law that
 * is checked, also where `law` only narrows its starts.
 */
function drawOthers<W extends rt.Machine, V>(
  r: Runner<W, V>,
  rng: Rng,
  law: rt.LawInfo<W>,
  mentions: Mentions<W>,
  trace: rt.Trace<V>,
): Others {
  if (law.params.length === 1) return [];
  const at = rng.below(trace.states.length);
  const call = trace.steps[at - 1]?.event;
  const places = call ? call.rule.params.map((p, i): Place => [p.type, call.args[i]]) : [];
  const there = Seen.all([...places, ...r.places(trace.states[at] as V)]);
  const draw = new Draw(rng, r.recursion, mentions, () => r.fresh(), there);
  return law.params.filter((_, i) => i !== law.trace).map((p) => [p, draw.value(p.type)] as const);
}

/** Why the law does not hold of a trace, in a fresh machine: that it is false, or what it stopped with. */
function ask<W extends rt.Machine, V>(
  r: Runner<W, V>,
  law: rt.LawInfo<W>,
  trace: rt.Trace<V>,
  others: Others,
): End | undefined {
  try {
    const args = others.map(([, v]) => v as unknown).toSpliced(law.trace, 0, trace);
    if (law.body(r.fresh(), args)) return undefined;
    return { end: new LawFalse(`${law.id} is false of a trace of ${trace.steps.length} steps`) };
  } catch (e) {
    return { end: e };
  }
}

/** What breaks the law on a prefix of `at` steps. */
interface Break extends End {
  readonly at: number;
}

/** The law on every prefix, the empty one included. Of those that break it the heaviest, then the shortest. */
function shortestBreak<W extends rt.Machine, V>(
  r: Runner<W, V>,
  law: rt.LawInfo<W>,
  trace: rt.Trace<V>,
  others: Others,
): Break | undefined {
  if (law.wholeDecides && ask(r, law, trace, others) === undefined) return undefined;
  return heaviest(trace.steps.length + 1, (at) => {
    const prefix = { steps: trace.steps.slice(0, at), states: trace.states.slice(0, at + 1) };
    const broke = ask(r, law, prefix, others);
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
  const mentions = r.mentions(law.id);
  const initial = Seen.all(r.places(r.program.value(r.fresh())));
  worlds: for (let i = 0; i < WORLDS; i++) {
    const own = new Rng(rng.next());
    const w = r.fresh();
    const draw = new Draw(own, r.recursion, mentions, () => r.fresh(), initial);
    // `w` is the initial world: from the second attempt on some states stay as they are there.
    for (const s of r.program.states) if (i === 0 || !draw.keeps()) s.set(w, draw.value(s.type));
    const world = r.program.value(w);
    let brokeWith: Others | undefined;
    for (const id of law.startsUnder) {
      const under = r.lawNamed(id);
      const alone = rt.still(world);
      for (let set = 0; set < setsOf(under); set++) {
        const others = drawOthers(r, own, under, mentions, alone);
        const broke = ask(r, under, alone, others);
        if (broke?.end instanceof LawFalse) continue worlds;
        if (broke !== undefined && under === law) brokeWith ??= others;
      }
    }
    return { world, brokeWith };
  }
  return undefined;
}

/** A trace, and why the call after its last step has no reply: the steps before it are a trace all the same. */
function traceFrom<W extends rt.Machine, V>(
  r: Runner<W, V>,
  rng: Rng,
  law: rt.LawInfo<W>,
  start: V | undefined,
): { readonly trace: rt.Trace<V>; readonly stopped: End | undefined } {
  const w = r.fresh();
  if (start !== undefined) r.enter(w, start);
  else {
    const calls = rng.below(r.config.prefix + 1);
    // Where every rule of the modules reaches a foreign body, only the initial world is known to be reached.
    for (let i = 0; i < calls && law.start.length > 0; i++) reply(w, randomEvent(r, w, rng, law, law.start));
  }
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
    steps.push({ event, reply: replied, before, after });
    states.push(after);
  }
  return { trace: { steps, states }, stopped: undefined };
}

/** A random call of one of the rules, its arguments drawn with the world it is made in in reach. */
function randomEvent<W extends rt.Machine, V>(
  r: Runner<W, V>,
  w: W,
  rng: Rng,
  law: rt.LawInfo<W>,
  rules: readonly rt.RuleInfo<W>[],
): rt.Event {
  const rule = rng.pick(rules);
  if (rule === undefined) throw new Exhausted("a trace with no rules");
  const there = Seen.all(r.places(r.program.value(w)));
  const draw = new Draw(rng, r.recursion, r.mentions(law.id), () => r.fresh(), there);
  return { rule: rule as rt.RuleInfo<never>, args: rule.params.map((p) => draw.value(p.type)) };
}

function reply<W extends rt.Machine>(w: W, event: rt.Event): rt.Reply {
  return rt.reply(event.rule as unknown as rt.RuleInfo<W>, w, event.args);
}
