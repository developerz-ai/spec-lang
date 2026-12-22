// A law over random traces. An odd trace starts from a random world the laws allow; an even one from the initial world
// after a few calls. Then come random calls of the rules the law traces, then the law's other parameters. The law must
// hold of every prefix.

import * as rt from "../../src/runtime/index.ts";
import type { Runner } from "./checks.ts";
import { record } from "./digest.ts";
import { CheckFailed, type End, heaviest } from "./ends.ts";
import { Draw, Exhausted, Pools } from "./generate.ts";
import { Rng, seedFor } from "./rng.ts";

/** Tries to draw one world the laws allow. */
const WORLDS = 200;

/** The law is false of a trace. */
class LawFalse extends CheckFailed {}

/** The law on its trace number `index`: throws what breaks it, or what stopped the trace. */
export function judgeTrace<W extends rt.Machine, V>(r: Runner<W, V>, law: rt.LawInfo<W>, index: number): void {
  const rng = new Rng(seedFor(r.config.seed, law.id, index));
  const start = index % 2 === 1 ? lawfulWorld(r, rng, law) : undefined;
  const { trace, stopped } = traceFrom(r, rng, law, start?.world);
  const others = start?.brokeWith ?? drawOthers(r, rng, law, trace.states);

  for (const s of trace.steps) record(() => stepType.show(s));
  r.recordWorld(trace.states.at(-1) as V);
  for (const [p, v] of others) record(() => `${p.name} = ${p.type.show(v)}`);

  const broke = shortestBreak(r, law, trace, others);
  // The start was drawn before the other parameters. Where they refute a law that is assumed there, no rule was judged.
  const neverAllowed =
    start !== undefined && broke?.at === 0 && broke.end instanceof LawFalse && law.startsUnder.includes(law.id);
  if (broke !== undefined && !neverAllowed) throw broke.end;
  // Of a trace that stopped nothing more is known.
  if (stopped !== undefined) throw stopped.end;
}

const stepType = new rt.StepType(rt.anyType);

/** The law's parameters but the trace, each with its value. */
type Others = readonly (readonly [rt.ParamInfo, unknown])[];

function drawOthers<W extends rt.Machine, V>(
  r: Runner<W, V>,
  rng: Rng,
  law: rt.LawInfo<W>,
  worlds: readonly V[],
): Others {
  const draw = new Draw(rng, r.recursion, Pools.of(r.program.states, worlds));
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
  worlds: for (let i = 0; i < WORLDS; i++) {
    const w = r.fresh();
    const draw = new Draw(rng, r.recursion);
    for (const s of r.program.states) s.set(w, draw.value(s.type));
    const world = r.program.value(w);
    let brokeWith: Others | undefined;
    for (const id of law.startsUnder) {
      const under = r.lawNamed(id);
      const others = drawOthers(r, rng, under, [world]);
      const broke = ask(r, under, rt.still(world), others);
      if (broke?.end instanceof LawFalse) continue worlds;
      if (broke !== undefined && under === law) brokeWith = others;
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
    for (let i = 0; i < calls && law.start.length > 0; i++) reply(w, randomEvent(r, w, rng, law.start));
  }
  const states: V[] = [r.program.value(w)];
  const steps: rt.Step<V>[] = [];
  for (let i = 0; i < r.config.steps; i++) {
    const before = states[i] as V;
    const event = randomEvent(r, w, rng, law.traced);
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

/** A random call of one of the rules, its arguments drawn with pools of the world it is made in. */
function randomEvent<W extends rt.Machine, V>(
  r: Runner<W, V>,
  w: W,
  rng: Rng,
  rules: readonly rt.RuleInfo<W>[],
): rt.Event {
  const rule = rng.pick(rules);
  if (rule === undefined) throw new Exhausted("a trace with no rules");
  const draw = new Draw(rng, r.recursion, Pools.of(r.program.states, [r.program.value(w)]));
  return { rule: rule as rt.RuleInfo<never>, args: rule.params.map((p) => draw.value(p.type)) };
}

function reply<W extends rt.Machine>(w: W, event: rt.Event): rt.Reply {
  return rt.reply(event.rule as unknown as rt.RuleInfo<W>, w, event.args);
}
