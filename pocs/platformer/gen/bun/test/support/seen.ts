// The values a draw may take again, or draw near: those of a world, of the call that led to it, of the constants a check
// reaches, and those drawn a moment ago.

import * as rt from "../../src/runtime/index.ts";
import type { Rng } from "./rng.ts";

/** The type a value stands at, the value, and the labels of its place, as those of a field. */
export type Place = readonly [rt.Type, unknown, (number | undefined)?];

/**
 * The numbers a draw leans on: those of one kind lean on each other, and on no others. A drawing whose numbers have a
 * type that only its own programs need declares its kind beside itself.
 */
export interface Numbers {
  /** Those at `Int`, at a range of it or at a word. */
  readonly ints: bigint;
  /** Lengths of time, in nanoseconds. */
  readonly times: bigint;
  /** Dates, in days from 1970-01-01. */
  readonly dates: bigint;
  /** Those at `Float` that are finite, whatever their unit. */
  readonly floats: number;
}

export type Kind = keyof Numbers;

/** Numbers by what a draw may take them as. */
export type Known = { readonly [K in Kind]?: readonly Numbers[K][] };

/** The numbers, the texts and the addresses that a check and all it reaches is written with. */
export interface Mentioned extends Known {
  readonly ints: readonly bigint[];
  readonly texts: readonly string[];
  /** Addresses. */
  readonly urls?: readonly string[];
}

/** What a check and all it reaches is written with. */
export interface Mentions<W> extends Mentioned {
  /** The constants with a written type. */
  readonly consts: (w: W) => readonly Place[];
}

/** What a check draws of a type that few programs have. A project has its file only when a check draws such a value. */
export interface Drawing<K extends Kind = Kind> {
  /** What the values are, for the next draw. */
  readonly kind: K;
  /** Whether it draws values of `type`. */
  draws(type: rt.Type): boolean;
  /** Every value of such a type comes soon, so none is drawn again on purpose. */
  readonly isFew?: true;
  /** A value of `type` as such a number; none when nothing is near it. */
  number(type: rt.Type, v: unknown): Numbers[K] | undefined;
  fresh(type: rt.Type, draw: Digits): unknown;
  /** The type without what this one asks besides: its value is one of that type too. */
  base?(type: rt.Type): rt.Type;
}

/** What a `Drawing` draws with. */
export interface Digits {
  readonly rng: Rng;
  /** What the check is written with. */
  readonly mentions: Mentioned;
  /** One the check mentions, one of the world, or one drawn a moment ago. */
  known<K extends Kind>(of: K): Numbers[K] | undefined;
  near(of: "ints" | "times"): bigint | undefined;
  range(of: Whole, near: () => bigint | undefined): bigint;
  magnitude(): bigint;
  value(type: rt.Type): unknown;
  word(): string;
  /** How many items a collection has, or characters a text; at most `most`. */
  size(most: number): number;
  /** Now and then a text the check mentions, one of the world or one drawn a moment ago, of those that fit. */
  knownText(fits: (text: string) => boolean): string | undefined;
}

/** The whole numbers of a range. */
export interface Whole {
  readonly lo: bigint;
  readonly hi: bigint;
  readonly inclusive: boolean;
}

/** Which values of a program are drawn again. Each type is looked at once. */
export class Repeats {
  private readonly itself = new Map<rt.Type, boolean>();
  private readonly somewhere = new Map<rt.Type, boolean>();

  constructor(readonly drawings: readonly Drawing[]) {}

  /**
   * Whether a value of `type` may be: a number, a text, a record, a sum with data, under any name and claim. Of the
   * others every value comes soon, or what they hold is drawn again.
   */
  is(type: rt.Type): boolean {
    return once(this.itself, type, () => {
      if (type instanceof rt.AliasType) return this.is(type.of);
      if (type instanceof rt.SumType) return !type.builtin && type.variants.some((v) => v.fields.length > 0);
      return (
        type instanceof rt.IntType ||
        type instanceof rt.TextType ||
        type instanceof rt.WhereType ||
        type instanceof rt.RecordType ||
        this.drawings.some((d) => d.isFew !== true && d.draws(type))
      );
    });
  }

  /** Whether one may be, or one in it. A type that holds itself does so in a record or a sum with data. */
  reaches(type: rt.Type): boolean {
    return once(this.somewhere, type, () => {
      if (this.is(type)) return true;
      if (type instanceof rt.AliasType) return this.reaches(type.of);
      if (type instanceof rt.MapType) return this.reaches(type.keys) || this.reaches(type.values);
      if (type instanceof rt.TupleType) return type.items.some((t) => this.reaches(t));
      const collects = type instanceof rt.OptionType || type instanceof rt.ListType || type instanceof rt.SetType;
      return collects && this.reaches(type.of);
    });
  }
}

function once(known: Map<rt.Type, boolean>, type: rt.Type, find: () => boolean): boolean {
  let is = known.get(type);
  if (is === undefined) {
    is = find();
    known.set(type, is);
  }
  return is;
}

/** What is there for a place under each set of labels: a value under a label is, only for one that is under it too. */
export class Sights {
  /** Each at the number of its labels. */
  private readonly sets: readonly Seen[];

  constructor(repeats: Repeats, places: readonly Place[] = []) {
    this.sets = (rt.hidesValues() ? [0, 1, 2, 3] : [0]).map((under) => new Seen(repeats, places, under));
  }

  from(labels: number): Seen {
    return this.sets[labels] ?? rt.stop("E-RUNTIME", "a label of a program that has none");
  }

  /** A value alone, not what it holds, of a place with these labels. */
  add(labels: number, type: rt.Type, v: unknown): void {
    this.sets.forEach((seen, under) => {
      if (isWithin(labels, under)) seen.add(type, v);
    });
  }
}

function isWithin(labels: number, under: number): boolean {
  return (labels | under) === under;
}

/** Values by the type they stand at, in the order they were seen. */
export class Seen {
  private readonly text: string[] = [];
  private readonly numbers = new Map<Kind, unknown[]>();
  private readonly typed = new Map<string, unknown[]>();

  constructor(
    private readonly repeats: Repeats,
    /** Where the first of them stand, each before what it holds: gone through when somebody asks, which many draws do not. */
    private places: readonly Place[] = [],
    /** The labels of the place they are for. */
    private readonly under = 0,
  ) {}

  private look(): void {
    const places = this.places;
    this.places = [];
    for (const [type, v, labels = 0] of places) if (isWithin(labels, this.under)) this.within(type, v);
  }

  /** Those that stand at `Text`. */
  get texts(): readonly string[] {
    this.look();
    return this.text;
  }

  numbersOf<K extends Kind>(of: K): readonly Numbers[K][] {
    this.look();
    return (this.numbers.get(of) ?? []) as readonly Numbers[K][];
  }

  of(type: rt.Type): readonly unknown[] {
    this.look();
    return this.typed.get(type.key) ?? [];
  }

  /** A value alone, not what it holds. */
  add(type: rt.Type, v: unknown): void {
    if (type instanceof rt.IntType) push(this.numbers, "ints", v);
    else if (type === rt.text) this.text.push(v as string);
    else {
      const drawing = this.repeats.drawings.find((d) => d.draws(type));
      const number = drawing?.number(type, v);
      if (drawing !== undefined && number !== undefined) push(this.numbers, drawing.kind, number);
    }
    push(this.typed, type.key, v);
  }

  private within(type: rt.Type, v: unknown): void {
    if (!this.repeats.reaches(type)) return;
    if (this.repeats.is(type)) this.add(type, v);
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
    } else {
      const base = this.repeats.drawings.find((d) => d.base !== undefined && d.draws(type))?.base?.(type);
      if (base !== undefined) this.within(base, v);
    }
  }

  private fields(fields: readonly rt.Field[], v: unknown): void {
    for (const f of fields) {
      if (isWithin(f.labels ?? 0, this.under)) this.within(f.type, (v as Record<string, unknown>)[f.prop]);
    }
  }
}

function push<K, V>(lists: Map<K, V[]>, key: K, v: V): void {
  const values = lists.get(key);
  if (values === undefined) lists.set(key, [v]);
  else values.push(v);
}
