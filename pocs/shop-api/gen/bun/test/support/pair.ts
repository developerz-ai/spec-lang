// A law over two traces: a run, and one beside it. The second begins in the same world and is the first with a few of its
// choices left out, changed, or others added between them, drawn as the engine draws them.

import * as rt from "../../src/runtime/index.ts";
import type { Runner, Runs, Traced } from "./checks.ts";
import { Close } from "./close.ts";
import type { End } from "./ends.ts";
import { LONG, made, randomEvent, type Start, startOf } from "./laws.ts";
import { Rng, seedFor } from "./rng.ts";

/** How often the second run goes its own way, at most. */
const EDITS = 4;

/** How many identities one choice can make here. */
const IDS = 1n << 20n;

/** What happens next in a trace: a call, or something by its number among what is possible there. */
export type Next =
  | { readonly kind: "call"; readonly event: rt.Event }
  /** One of the things that wait runs, a delivery comes once more, or one of those that are due next happens. */
  | { readonly kind: "ready" | "again" | "due"; readonly at: number }
  /** So much time passes, and what falls due happens on the way with all it causes. */
  | { readonly kind: "advance"; readonly by: bigint }
  | { readonly kind: "crash" };

interface Choice {
  readonly next: Next;
  /** Where the draws begin that say which of several comes first while it happens. */
  readonly order: bigint;
}

/** One of the two, choice after choice. */
export interface Side<W extends rt.Machine, V> {
  readonly w: W;
  /** The world it began in. */
  readonly start: V;
  readonly steps: readonly rt.Step<V>[];
  /** What happens next, drawn in the world as it is; nothing when nothing can. */
  drawn(rng: Rng, law: rt.LawInfo<W>, close?: Close<W>): Next | undefined;
  /** Makes it, and draws from `order` which of several comes first; false when it is not possible here. */
  does(next: Next, order: Rng): boolean;
  /** What is drawn from here on begins at `seed`, and identities are counted from `ids`. */
  chance(seed: bigint, ids: bigint): void;
  /** How many identities were made. */
  made(): bigint;
}

/** Two of them that begin in one world. */
export type Sides<W extends rt.Machine, V> = (
  r: Runner<W, V>,
  rng: Rng,
  law: rt.LawInfo<W>,
  seed: bigint,
  start: Start<W, V>,
) => readonly [Side<W, V>, Side<W, V>];

/** A run of a program in which nothing waits. */
class Plain<W extends rt.Machine, V> implements Side<W, V> {
  readonly steps: rt.Step<V>[] = [];

  constructor(
    private readonly r: Runner<W, V>,
    readonly w: W,
    readonly start: V,
  ) {}

  drawn(rng: Rng, law: rt.LawInfo<W>, close?: Close<W>): Next | undefined {
    const event = randomEvent(this.r, this.w, rng, law, close?.rules ?? law.traced, close);
    return event && { kind: "call", event };
  }

  does(next: Next): boolean {
    if (next.kind !== "call") return false;
    const { event } = next;
    const before = this.steps.at(-1)?.after ?? this.start;
    if (this.r.program.owners?.areOwned(event, before as object) === false) return false;
    const reply = made(event, () => rt.reply(event.rule as unknown as rt.RuleInfo<W>, this.w, event.args));
    if (reply === undefined) return false;
    this.steps.push({ event, reply, before, after: this.r.program.value(this.w), at: 0n });
    return true;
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
  start: Start<W, V>,
): readonly [Side<W, V>, Side<W, V>] {
  const [w, beside] = [startOf(r, rng, law, start), start.from === "given" ? start.begin() : r.fresh()];
  beside.restore(w.save());
  const began = r.program.value(w);
  return [new Plain(r, w, began), new Plain(r, beside, began)];
}

/**
 * The chance of the two: a call draws from a row of its own, which is given by the call and by how many like it came
 * before. So what one caller is answered does not hang on what the others did.
 */
class Chances {
  /** How often each choice was made in this run, as text: a call as it is shown, any other by its order. */
  private readonly likes = new Map<string, number>();

  constructor(
    private readonly seed: bigint,
    /** The number of the first choice. */
    private readonly from: bigint,
    /** The number of each choice of either run, in the order they were made, those of the first run first. */
    readonly numbers = new Map<string, bigint>(),
  ) {}

  /** Of the run beside this one, which is over: what both do has one number. */
  beside(): Chances {
    return new Chances(this.seed, this.from, this.numbers);
  }

  /** `choice` in `side`; false when it is not possible there. */
  make<W extends rt.Machine, V>(side: Side<W, V>, { next, order }: Choice, rng = new Rng(order)): boolean {
    const what = next.kind === "call" ? rt.event.show(next.event) : `${order}`;
    const like = this.likes.get(what) ?? 0;
    this.likes.set(what, like + 1);
    const key = `${like} ${what}`;
    const number = this.numbers.get(key) ?? this.from + BigInt(this.numbers.size);
    this.numbers.set(key, number);
    side.chance(next.kind === "call" ? seedFor(this.seed, what, like) : order, number * IDS);
    const done = side.does(next, rng);
    if (side.made() > number * IDS + IDS) {
      rt.stop("E-RUNTIME", `one call took more than ${IDS} fresh ids, where two runs are compared`);
    }
    return done;
  }
}

/** What the second run does at a choice of the first, and behind the last. */
interface Place {
  /** How many choices of its own it makes first. */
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
  return (r: Runner<W, V>, rng: Rng, law: rt.LawInfo<W>, index: number, start: Start<W, V>): Runs<V> => {
    const seed = seedFor(r.config.seed, `${law.id}#world`, index);
    const [first, second] = sides(r, rng, law, seed, start);
    const chances = new Chances(seed, first.made() / IDS + 1n);
    // Those of the first that were possible, each with how many steps there were after it.
    const choices: (readonly [Choice, number])[] = [];
    const close = Close.draw(rng, law, index);
    const one = ended(first, () => {
      for (let i = 0; i < r.config.steps && first.steps.length < LONG; i++) {
        const next = first.drawn(rng, law, close);
        if (next === undefined) break;
        const choice = { next, order: rng.state() };
        if (chances.make(first, choice, rng)) choices.push([choice, first.steps.length]);
      }
    });
    const own = chances.beside();
    const ends = [[0, 0]];
    // How many steps the first has by now.
    let done = 0;
    let stopped: End | undefined;
    // A draw that finds nothing ends the check; only what happens ends the run.
    const turn = (choice: Choice | undefined): boolean => {
      if (choice !== undefined) stopped = ended(second, () => own.make(second, choice)).stopped;
      ends.push([done, second.steps.length]);
      return stopped === undefined;
    };
    run: for (const [at, place] of placesOf(rng, choices.length).entries()) {
      for (let i = 0; i < place.own; i++) {
        const next = second.drawn(rng, law);
        if (next !== undefined && !turn({ next, order: rng.next() })) break run;
      }
      const there = choices[at];
      if (there === undefined) break;
      const [choice, steps] = there;
      done = steps;
      const same = place.way === "same" ? choice : undefined;
      if (!turn(place.way === "changed" ? changed(r, second, rng, law, choice) : same)) break;
    }
    return { all: [one, { ...ended(second, () => {}), stopped }], ends };
  };
}

/** The side as a trace, after `goes`, and what that stopped with. */
function ended<W extends rt.Machine, V>(side: Side<W, V>, goes: () => void): Traced<V> {
  let stopped: End | undefined;
  try {
    goes();
  } catch (end) {
    stopped = { end };
  }
  return { trace: { steps: side.steps, states: [side.start, ...side.steps.map((s) => s.after)] }, stopped };
}

/** The choice with one of the arguments of its call taken from another of the same rule, drawn where the second run is. */
function changed<W extends rt.Machine, V>(
  r: Runner<W, V>,
  second: Side<W, V>,
  rng: Rng,
  law: rt.LawInfo<W>,
  { next, order }: Choice,
): Choice | undefined {
  if (next.kind !== "call" || next.event.args.length === 0) return undefined;
  const { rule, args } = next.event;
  const other = randomEvent(r, second.w, rng, law, [rule as unknown as rt.RuleInfo<W>]);
  if (other === undefined) return undefined;
  const at = rng.below(args.length);
  return { next: { kind: "call", event: { rule, args: args.with(at, other.args[at]) } }, order };
}
