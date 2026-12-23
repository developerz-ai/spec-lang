// The values a draw may take again, or draw near: those of a world, of the call that led to it, of the constants a check
// reaches, and those drawn a moment ago.

import * as rt from "../../src/runtime/index.ts";
import type { Rng } from "./rng.ts";

/** A value and the type it stands at. */
export type Place = readonly [rt.Type, unknown];

/**
 * The numbers a draw leans on: those of one kind lean on each other, and on no others. A drawing whose numbers have a
 * type that only its own programs need declares its kind beside itself.
 */
export interface Numbers {
  /** Those at `Int`, at a range of it or at a word. */
  readonly ints: bigint;
  /** Lengths of time, in nanoseconds. */
  readonly times: bigint;
  /** Those at `Float` that are finite, whatever their unit. */
  readonly floats: number;
}

export type Kind = keyof Numbers;

/** Numbers by what a draw may take them as. */
export type Known = { readonly [K in Kind]?: readonly Numbers[K][] };

/** What a check and all it reaches is written with. */
export interface Mentions<W> extends Known {
  readonly ints: readonly bigint[];
  readonly texts: readonly string[];
  /** The constants with a written type. */
  readonly consts: (w: W) => readonly Place[];
}

/** What a check draws of a type that few programs have. A project has its file only when a check draws such a value. */
export interface Drawing<K extends Kind = Kind> {
  /** What the values are, for the next draw. */
  readonly kind: K;
  /** Whether it draws values of `type`. */
  draws(type: rt.Type): boolean;
  /** A value of `type` as such a number; none when nothing is near it. */
  number(type: rt.Type, v: unknown): Numbers[K] | undefined;
  fresh(type: rt.Type, draw: Digits): unknown;
}

/** What a `Drawing` draws with. */
export interface Digits {
  readonly rng: Rng;
  /** One the check mentions, one of the world, or one drawn a moment ago. */
  known<K extends Kind>(of: K): Numbers[K] | undefined;
  near(of: "ints" | "times"): bigint | undefined;
  range(of: Whole, near: () => bigint | undefined): bigint;
  magnitude(): bigint;
}

/** The whole numbers of a range. */
export interface Whole {
  readonly lo: bigint;
  readonly hi: bigint;
  readonly inclusive: boolean;
}

/** Values by the type they stand at, in the order they were seen. */
export class Seen {
  /** Those that stand at `Text`. */
  readonly texts: string[] = [];
  private readonly numbers = new Map<Kind, unknown[]>();
  private readonly typed = new Map<string, unknown[]>();

  constructor(private readonly drawings: readonly Drawing[]) {}

  /** The value at each place, then what it holds, in order. */
  static all(drawings: readonly Drawing[], places: Iterable<Place>): Seen {
    const seen = new Seen(drawings);
    for (const [type, v] of places) seen.within(type, v);
    return seen;
  }

  numbersOf<K extends Kind>(of: K): readonly Numbers[K][] {
    return (this.numbers.get(of) ?? []) as readonly Numbers[K][];
  }

  of(type: rt.Type): readonly unknown[] {
    return this.typed.get(type.key) ?? [];
  }

  /** A value alone, not what it holds. */
  add(type: rt.Type, v: unknown): void {
    if (type instanceof rt.IntType) push(this.numbers, "ints", v);
    else if (type instanceof rt.TextType) this.texts.push(v as string);
    else {
      const drawing = this.drawings.find((d) => d.draws(type));
      const number = drawing?.number(type, v);
      if (drawing !== undefined && number !== undefined) push(this.numbers, drawing.kind, number);
    }
    push(this.typed, type.key, v);
  }

  private within(type: rt.Type, v: unknown): void {
    if (repeats(type, this.drawings)) this.add(type, v);
    if (type instanceof rt.WhereType) this.within(type.base, v);
    else if (type instanceof rt.AliasType) this.within(type.of, v);
    else if (type instanceof rt.OptionType) {
      const option = v as rt.Option<unknown>;
      if (option.kind === "Some") this.within(type.of, option.value);
    } else if (type instanceof rt.ListType) for (const x of v as readonly unknown[]) this.within(type.of, x);
    else if (type instanceof rt.SetType) for (const x of v as rt.OrdSet<unknown>) this.within(type.of, x);
    else if (type instanceof rt.MapType) {
      for (const [k, x] of v as rt.OrdMap<unknown, unknown>) {
        this.within(type.keys, k);
        this.within(type.values, x);
      }
    } else if (type instanceof rt.TupleType) {
      for (const [i, t] of type.items.entries()) this.within(t, (v as readonly unknown[])[i]);
    } else if (type instanceof rt.RecordType) this.fields(type.fields, v);
    else if (type instanceof rt.SumType && !type.builtin) {
      this.fields(type.variantOf(v as { readonly kind: string })?.fields ?? [], v);
    }
  }

  private fields(fields: readonly rt.Field[], v: unknown): void {
    for (const f of fields) this.within(f.type, (v as Record<string, unknown>)[f.prop]);
  }
}

function push<K, V>(lists: Map<K, V[]>, key: K, v: V): void {
  const values = lists.get(key);
  if (values === undefined) lists.set(key, [v]);
  else values.push(v);
}

/**
 * Whether a value of `type` may be drawn again: a number, a text, a record, a sum with data, under any name and claim.
 * Of the others every value comes soon, or what they hold is drawn again.
 */
export function repeats(type: rt.Type, drawings: readonly Drawing[]): boolean {
  if (type instanceof rt.AliasType) return repeats(type.of, drawings);
  if (type instanceof rt.SumType) return !type.builtin && type.variants.some((v) => v.fields.length > 0);
  return (
    type instanceof rt.IntType ||
    type instanceof rt.TextType ||
    type instanceof rt.WhereType ||
    type instanceof rt.RecordType ||
    drawings.some((d) => d.draws(type))
  );
}
