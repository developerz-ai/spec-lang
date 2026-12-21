// A law over random traces. An odd trace starts from a random world every law allows; an even one from the initial
// world after a few calls. Then come random calls of the rules the law traces, then the law's other parameters.

import * as rt from "../../src/runtime/index.ts";
import type { Runner } from "./checks.ts";
import { record } from "./digest.ts";
import { Draw, Exhausted, Pools } from "./generate.ts";
import { Rng, seedFor } from "./rng.ts";

/** Tries to draw one world the laws allow. */
const WORLDS = 200;

/** Whether the law holds on its trace number `index`, or the trace judges nothing: its start was never lawful. */
export function lawHolds<W extends rt.Machine, V>(r: Runner<W, V>, law: rt.LawInfo<W>, index: number): boolean {
  const rng = new Rng(seedFor(r.config.seed, law.id, index));
  const start = index % 2 === 1 ? lawfulWorld(r, rng) : undefined;
  const trace = traceFrom(r, rng, law, start);
  const others = drawOthers(r, rng, law, trace.states);

  for (const s of trace.steps) record(() => stepType.show(s));
  r.recordWorld(trace.states.at(-1) as V);
  for (const [p, v] of others) record(() => `${p.name} = ${p.type.show(v)}`);

  if (judge(r, law, trace, others)) return true;
  // The start was drawn before the other parameters. Where they refute it, no rule was judged.
  return start !== undefined && !allows(r, law, start, others);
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

/** The law's own answer on a trace, in a fresh machine. */
function judge<W extends rt.Machine, V>(
  r: Runner<W, V>,
  law: rt.LawInfo<W>,
  trace: rt.Trace<V>,
  others: Others,
): boolean {
  return law.body(r.fresh(), others.map(([, v]) => v as unknown).toSpliced(law.trace, 0, trace));
}

/** Whether the law is true of a world alone. */
function allows<W extends rt.Machine, V>(r: Runner<W, V>, law: rt.LawInfo<W>, world: V, others: Others): boolean {
  try {
    return judge(r, law, rt.still(world), others);
  } catch {
    return false;
  }
}

/** A world drawn from the states' declared types on which every law holds. */
function lawfulWorld<W extends rt.Machine, V>(r: Runner<W, V>, rng: Rng): V | undefined {
  for (let i = 0; i < WORLDS; i++) {
    const w = r.fresh();
    const draw = new Draw(rng, r.recursion);
    for (const s of r.program.states) s.set(w, draw.value(s.type));
    const world = r.program.value(w);
    if (r.program.laws.every((law) => allows(r, law, world, drawOthers(r, rng, law, [world])))) return world;
  }
  return undefined;
}

function traceFrom<W extends rt.Machine, V>(
  r: Runner<W, V>,
  rng: Rng,
  law: rt.LawInfo<W>,
  start: V | undefined,
): rt.Trace<V> {
  const w = r.fresh();
  if (start !== undefined) r.enter(w, start);
  else for (let left = rng.below(r.config.prefix + 1); left > 0; left--) call(r, w, rng, law.start);
  const states: V[] = [r.program.value(w)];
  const steps: rt.Step<V>[] = [];
  for (let i = 0; i < r.config.steps; i++) {
    const before = states[i] as V;
    const [event, reply] = call(r, w, rng, law.traced);
    const after = r.program.value(w);
    steps.push({ event, reply, before, after });
    states.push(after);
  }
  return { steps, states };
}

/** One random call of one of the rules, its arguments drawn with pools of the world it is made in. */
function call<W extends rt.Machine, V>(
  r: Runner<W, V>,
  w: W,
  rng: Rng,
  rules: readonly rt.RuleInfo<W>[],
): readonly [rt.Event, rt.Reply] {
  const rule = rng.pick(rules);
  if (rule === undefined) throw new Exhausted("a trace with no rules");
  const draw = new Draw(rng, r.recursion, Pools.of(r.program.states, [r.program.value(w)]));
  const args = rule.params.map((p) => draw.value(p.type));
  return [{ rule: rule as rt.RuleInfo<never>, args }, rt.reply(rule, w, args)];
}
