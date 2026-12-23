// A law over two traces: a run, and one beside it. The second begins in the same world and is the first with a few of its
// calls left out, changed, or others added between them, drawn as the engine draws them. In neither does anything happen
// but calls.

import * as rt from "../../src/runtime/index.ts";
import type { Runner, Runs, Traced } from "./checks.ts";
import type { End } from "./ends.ts";
import { randomEvent, startOf } from "./laws.ts";
import { type Rng, seedFor } from "./rng.ts";

/** How often the second run goes its own way, at most. */
const EDITS = 4;

/** How many identities one call can make here. */
const IDS = 1n << 20n;

/** One of the two, call after call. */
export interface Side<W, V> {
  readonly w: W;
  /** The world it began in. */
  readonly start: V;
  readonly steps: readonly rt.Step<V>[];
  /** A call from outside, and the step that it is. */
  calls(event: rt.Event): void;
  /** What is drawn from here on begins at `seed`, and identities are counted from `ids`. */
  chance(seed: bigint, ids: bigint): void;
  /** How many identities were made. */
  made(): bigint;
}

/** Two of them that begin in one world: in `start`, or where random calls of the law's start rules lead. */
export type Sides<W extends rt.Machine, V> = (
  r: Runner<W, V>,
  rng: Rng,
  law: rt.LawInfo<W>,
  seed: bigint,
  start: V | undefined,
) => readonly [Side<W, V>, Side<W, V>];

/** A run of a program in which nothing waits. */
class Plain<W extends rt.Machine, V> implements Side<W, V> {
  readonly steps: rt.Step<V>[] = [];

  constructor(
    private readonly r: Runner<W, V>,
    readonly w: W,
    readonly start: V,
  ) {}

  calls(event: rt.Event): void {
    const before = this.steps.at(-1)?.after ?? this.start;
    const reply = rt.reply(event.rule as unknown as rt.RuleInfo<W>, this.w, event.args);
    this.steps.push({ event, reply, before, after: this.r.program.value(this.w), at: 0n });
  }

  chance(): void {}

  made(): bigint {
    return 0n;
  }
}

export function plain<W extends rt.Machine, V>(
  r: Runner<W, V>,
  rng: Rng,
  law: rt.LawInfo<W>,
  _seed: bigint,
  start: V | undefined,
): readonly [Side<W, V>, Side<W, V>] {
  const [w, beside] = [startOf(r, rng, law, start), r.fresh()];
  beside.restore(w.save());
  const began = r.program.value(w);
  return [new Plain(r, w, began), new Plain(r, beside, began)];
}

/**
 * The chance of the two: a call draws from a row of its own, which is given by the call and by how many like it came
 * before. So what one caller is answered does not hang on what the others did.
 */
class Chances {
  /** How often each call was made in this run, as text. */
  private readonly likes = new Map<string, number>();

  constructor(
    private readonly seed: bigint,
    /** The number of the first call. */
    private readonly from: bigint,
    /** The number of each call of either run, in the order they were made, those of the first run first. */
    readonly numbers = new Map<string, bigint>(),
  ) {}

  /** Of the run beside this one, which is over: a call that both make has one number. */
  beside(): Chances {
    return new Chances(this.seed, this.from, this.numbers);
  }

  /** `event` as the next call of `side`. */
  make<W, V>(side: Side<W, V>, event: rt.Event): void {
    const call = rt.event.show(event);
    const like = this.likes.get(call) ?? 0;
    this.likes.set(call, like + 1);
    const key = `${like} ${call}`;
    const number = this.numbers.get(key) ?? this.from + BigInt(this.numbers.size);
    this.numbers.set(key, number);
    side.chance(seedFor(this.seed, call, like), number * IDS);
    side.calls(event);
    if (side.made() > number * IDS + IDS) {
      rt.stop("E-RUNTIME", `one call took more than ${IDS} fresh ids, where two runs are compared`);
    }
  }
}

/** What the second run does where the first makes a call, and behind the last. */
interface Place {
  /** How many calls of its own it makes first. */
  own: number;
  way: "same" | "without" | "changed";
}

function placesOf(rng: Rng, n: number): readonly Place[] {
  const places = Array.from({ length: n + 1 }, (): Place => ({ own: 0, way: "same" }));
  for (let edits = rng.below(EDITS); edits >= 0; edits--) {
    const at = rng.below(n + 1);
    const how = rng.below(4);
    const place = places[at] as Place;
    if (how === 3 || at === n) place.own += 1;
    else if (how < 2) place.way = "without";
    else if (place.way === "same") place.way = "changed";
  }
  return places;
}

/** Trace number `index` of a law that compares two, and the one beside it. */
export function pairs<W extends rt.Machine, V>(sides: Sides<W, V>) {
  return (r: Runner<W, V>, rng: Rng, law: rt.LawInfo<W>, index: number, start: V | undefined): Runs<V> => {
    const seed = seedFor(r.config.seed, `${law.id}#world`, index);
    const [first, second] = sides(r, rng, law, seed, start);
    const chances = new Chances(seed, first.made() / IDS + 1n);
    const one = ended(first, () => {
      for (let i = 0; i < r.config.steps; i++) chances.make(first, randomEvent(r, first.w, rng, law, law.traced));
    });
    const ends = [[0, 0]];
    const own = chances.beside();
    // A draw that finds nothing ends the check; only a call that stops ends the run.
    const make = (event: rt.Event, done: number): End | undefined => {
      const { stopped } = ended(second, () => own.make(second, event));
      ends.push([done, second.steps.length]);
      return stopped;
    };
    let stopped: End | undefined;
    for (const [at, place] of placesOf(rng, first.steps.length).entries()) {
      for (let i = 0; i < place.own && stopped === undefined; i++) {
        const event = randomEvent(r, second.w, rng, law, law.traced);
        // The order in which what a call causes would come.
        rng.next();
        stopped = make(event, at);
      }
      const event = first.steps[at]?.event;
      if (stopped !== undefined || event === undefined) break;
      const next = place.way === "changed" ? changed(r, second, rng, law, event) : event;
      if (place.way === "without" || next === undefined) ends.push([at + 1, second.steps.length]);
      else stopped = make(next, at + 1);
      if (stopped !== undefined) break;
    }
    return { all: [one, { ...ended(second, () => {}), stopped }], ends };
  };
}

/** The side as a trace, after `goes`, and what that stopped with. */
function ended<W, V>(side: Side<W, V>, goes: () => void): Traced<V> {
  let stopped: End | undefined;
  try {
    goes();
  } catch (end) {
    stopped = { end };
  }
  return { trace: { steps: side.steps, states: [side.start, ...side.steps.map((s) => s.after)] }, stopped };
}

/** The call with one of its arguments taken from another call of its rule, drawn where the second run is, if it has any. */
function changed<W extends rt.Machine, V>(
  r: Runner<W, V>,
  second: Side<W, V>,
  rng: Rng,
  law: rt.LawInfo<W>,
  event: rt.Event,
): rt.Event | undefined {
  if (event.args.length === 0) return undefined;
  const other = randomEvent(r, second.w, rng, law, [event.rule as unknown as rt.RuleInfo<W>]);
  const at = rng.below(event.args.length);
  return { ...event, args: event.args.with(at, other.args[at]) };
}
