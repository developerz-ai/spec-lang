// The spec-lang runtime of the TypeScript printer: what a trace must still reach, `t.eventually(p)` and
// `t.within(d, p)`. The states behind its last step count too, as far as they were watched.

import { Open, stop } from "./failure.ts";
import { type Step, type Tail, type Trace, timeOf } from "./world.ts";

/** What is known of a trace that nobody watched after its last step. */
const UNWATCHED: Tail<never> = { states: [], rest: false, end: 0n };

/** Whether `holds` of a state from `here` on: a step, a state, or else the start of the trace. */
export function eventually<V extends object>(t: Trace<V>, holds: (w: V) => boolean, here?: Step<V> | V): boolean {
  return reaches(t, holds, here, undefined);
}

/** The same of a state no later than `limit` after the first of them. */
export function within<V extends object>(
  t: Trace<V>,
  limit: bigint,
  holds: (w: V) => boolean,
  here?: Step<V> | V,
): boolean {
  if (limit < 0n) stop("E-CLAIM", "`within` less than nothing");
  return reaches(t, holds, here, limit);
}

function reaches<V extends object>(
  t: Trace<V>,
  holds: (w: V) => boolean,
  here: Step<V> | V | undefined,
  limit: bigint | undefined,
): boolean {
  const { states, rest, end } = t.tail ?? UNWATCHED;
  const from = here === undefined ? 0 : placeOf(t, states, here);
  const all = t.states.length + states.length;
  const at = (i: number) => (i < t.states.length ? t.states[i] : states[i - t.states.length]) as V;
  const until = limit === undefined ? undefined : timeOf(at(from)) + limit;
  for (let i = from; i < all; i++) {
    const w = at(i);
    if (until !== undefined && timeOf(w) > until) return false;
    if (holds(w)) return true;
  }
  // Everything before the end of the tail was seen, and at rest nothing happens any more.
  if (rest || (until !== undefined && until < end)) return false;
  throw new Open();
}

/** The number of a state in the trace and behind it; of a step, that of the state after it. */
function placeOf<V extends object>(t: Trace<V>, tail: readonly V[], here: Step<V> | V): number {
  const step = t.steps.indexOf(here as Step<V>);
  if (step >= 0) return step + 1;
  const state = t.states.indexOf(here as V);
  if (state >= 0) return state;
  const later = tail.indexOf(here as V);
  return later >= 0 ? t.states.length + later : stop("E-RUNTIME", "a step that the trace does not have");
}
