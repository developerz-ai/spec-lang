// A close trace: some of the rules, about a few of the things that the world holds, near the moments that this one keeps.
// What a program does wrong shows mostly in several calls about the same thing, and calls drawn from all there is seldom
// meet. Some of the rules, since other mistakes show only where nobody does one of them.

import * as rt from "../../src/runtime/index.ts";
import type { Draw } from "./generate.ts";
import type { Rng } from "./rng.ts";

/** The things of one type: those that the trace knows, and how many it may. */
interface Few<W> {
  readonly thing: rt.Thing<W>;
  readonly most: number;
  readonly known: unknown[];
}

/** What a close trace is about. */
export class Close<W> {
  private constructor(
    /** The rules it calls. */
    readonly rules: readonly rt.RuleInfo<W>[],
    private readonly things: readonly Few<W>[],
  ) {}

  /** Of the trace with this number; nothing where that is as any other. */
  static draw<W>(rng: Rng, law: rt.LawInfo<W>, index: number): Close<W> | undefined {
    if (index % 4 < 2) return undefined;
    const some = law.traced.filter(() => rng.chance(1, 2));
    const things = (law.things ?? []).map((thing) => ({ thing, most: 1 + rng.below(3), known: [] }));
    return new Close(some.length > 0 ? some : law.traced, things);
  }

  /** While it knows fewer things of a type than it may, one more of those that are there joins them. */
  looks(world: unknown, rng: Rng): void {
    for (const { thing, most, known } of this.things) {
      while (known.length < most) {
        const others: unknown[] = [];
        for (const state of thing.states) {
          const [type, keys] = keysOf((world as Record<string, unknown>)[state]);
          const isNew = (key: unknown) => ![...known, ...others].some((k) => type.compare(k, key) === 0);
          for (const key of keys) if (isNew(key)) others.push(key);
        }
        if (others.length === 0) break;
        known.push(rng.pick(others));
      }
    }
  }

  /** What parameter `i` of `rule` is about; nothing where it is drawn as in any trace. */
  argument(rule: unknown, i: number, draw: Draw): { readonly value: unknown } | undefined {
    const few = this.things.find(({ thing }) => thing.params.some(([r, at]) => r === rule && at === i));
    if (few === undefined || few.known.length === 0) return undefined;
    const isOne = few.known.length === few.most || draw.keeps();
    return isOne ? { value: draw.rng.pick(few.known) } : undefined;
  }
}

function keysOf(state: unknown): readonly [rt.Type, readonly unknown[]] {
  if (state instanceof rt.OrdMap) return [state.keyType, [...state].map(([key]) => key)];
  if (state instanceof rt.OrdSet) return [state.type, [...state]];
  return rt.stop("E-RUNTIME", "the things of a law key a state that is neither a `Map` nor a `Set`");
}
