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

/** What a check draws of a type that few programs have. A project has its file only when a check draws such a value, or finds
 *  one among its constants. */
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
  /** What `one` draws for a place with these labels beside those around it. */
  under<T>(labels: number, one: () => T): T;
  /** So many items of one collection. */
  enclosed<T>(size: number, one: () => T): T[];
  word(): string;
  /** How many items a collection has, or characters a text; at most `most`. */
  size(most: number): number;
  /** Now and then a text the check mentions, one of the world or one drawn a moment ago, of those that fit. */
  knownText(fits: (text: string) => boolean): string | undefined;
  /** How many items a collection has here. */
  count(): number;
  /** What a size becomes in `least..=most`: one of the two now and then, else itself or the end closest to it. */
  fitted(size: number, least: number, most: number): number;
}

/** The whole numbers of a range. */
export interface Whole {
  readonly lo: bigint;
  readonly hi: bigint;
  readonly inclusive: boolean;
}

/** Puts a value, and then what it holds, where the next draw finds it. */
type Walk = (seen: Seen, v: unknown) => unknown;

/** Which values of a program are drawn again. Each type is looked at once. */
export class Repeats {
  private readonly itself = new Map<rt.Type, boolean>();
  private readonly somewhere = new Map<rt.Type, boolean>();
  private readonly adds = new Map<rt.Type, Walk>();
  private readonly walks = new Map<rt.Type, Walk | undefined>();
  /** The number of each declared type, by its key. */
  private readonly slots = new Map<string, number>();

  constructor(readonly drawings: readonly Drawing[]) {}

  /**
   * Whether a value of `type` may be: a number, a text, an id, a record, a sum with data, under any name and
   * claim. Of the others every value comes soon, or what they hold is drawn again.
   */
  is(type: rt.Type): boolean {
    return once(this.itself, type, () => {
      if (type instanceof rt.AliasType) return this.is(type.of);
      if (type instanceof rt.SumType) return !type.builtin && type.variants.some((v) => v.fields.length > 0);
      return (
        type instanceof rt.IntType ||
        type instanceof rt.TextType ||
        type instanceof rt.IdType ||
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

  /** How a value of `type` is gone through; none where nothing in it is drawn again. */
  walk(type: rt.Type): Walk | undefined {
    return once(this.walks, type, () => (this.reaches(type) ? this.through(type) : undefined));
  }

  private through(type: rt.Type): Walk | undefined {
    const inside = this.inside(type);
    if (!this.is(type)) return inside;
    const add = this.add(type);
    if (inside === undefined) return add;
    return (seen, v) => {
      add(seen, v);
      inside(seen, v);
    };
  }

  /** The number that stands for the declared type. */
  slot(type: rt.Type): number {
    return once(this.slots, type.key, () => this.slots.size);
  }

  /** How a value of `type` alone, not what it holds, is put where a draw finds it. */
  add(type: rt.Type): Walk {
    return once(this.adds, type, () => this.adding(type));
  }

  private adding(type: rt.Type): Walk {
    const slot = this.slot(type);
    if (type instanceof rt.IntType) {
      return (seen, v) => {
        seen.list("ints").push(v);
        seen.at(slot).push(v);
      };
    }
    if (type === rt.text) {
      return (seen, v) => {
        seen.text.push(v as string);
        seen.at(slot).push(v);
      };
    }
    const drawing = this.drawings.find((d) => d.draws(type));
    if (drawing === undefined) return (seen, v) => seen.at(slot).push(v);
    return (seen, v) => {
      const number = drawing.number(type, v);
      if (number !== undefined) seen.list(drawing.kind).push(number);
      seen.at(slot).push(v);
    };
  }

  private inside(type: rt.Type): Walk | undefined {
    if (type instanceof rt.WhereType) return this.walk(type.base);
    if (type instanceof rt.AliasType) return this.walk(type.of);
    if (type instanceof rt.OptionType) {
      const of = this.walk(type.of);
      return (seen, v) => {
        const option = v as rt.Option<unknown>;
        if (option.kind === "Some") of?.(seen, option.value);
      };
    }
    if (type instanceof rt.ListType || type instanceof rt.SetType) {
      const of = this.walk(type.of);
      return (seen, v) => {
        for (const x of v as Iterable<unknown>) of?.(seen, x);
      };
    }
    if (type instanceof rt.MapType) {
      const [keys, values] = [this.walk(type.keys), this.walk(type.values)];
      return (seen, v) => {
        for (const [k, x] of v as rt.OrdMap<unknown, unknown>) {
          keys?.(seen, k);
          values?.(seen, x);
        }
      };
    }
    if (type instanceof rt.TupleType) {
      const items = type.items.map((t) => this.walk(t));
      return (seen, v) => {
        for (const [i, item] of items.entries()) item?.(seen, (v as readonly unknown[])[i]);
      };
    }
    if (type instanceof rt.RecordType) return this.fields(() => type.fields);
    if (type instanceof rt.SumType && !type.builtin) {
      const variants = new Map(type.variants.map((v) => [v.name, this.fields(() => v.fields)]));
      return (seen, v) => variants.get((v as { readonly kind: string }).kind)?.(seen, v);
    }
    const base = this.drawings.find((d) => d.base !== undefined && d.draws(type))?.base?.(type);
    return base && this.walk(base);
  }

  /** Those of one record or variant, which are looked at with the first value: they may hold the type they are in. */
  private fields(of: () => readonly rt.Field[]): Walk {
    let walked: readonly { readonly prop: string; readonly labels: number; readonly walk: Walk }[] | undefined;
    return (seen, v) => {
      walked ??= of().flatMap(({ prop, labels = 0, type }) => {
        const walk = this.walk(type);
        return walk === undefined ? [] : [{ prop, labels, walk }];
      });
      for (const f of walked) if (isWithin(f.labels, seen.under)) f.walk(seen, (v as Record<string, unknown>)[f.prop]);
    };
  }
}

function once<K, V>(known: Map<K, V>, key: K, find: () => V): V {
  if (!known.has(key)) known.set(key, find());
  return known.get(key) as V;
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
  readonly text: string[] = [];
  private readonly numbers: { [K in Kind]?: unknown[] } = {};
  private readonly typed: (unknown[] | undefined)[] = [];

  constructor(
    private readonly repeats: Repeats,
    /** Where the first of them stand, each before what it holds: gone through when somebody asks, which many draws do not. */
    private places: readonly Place[] = [],
    /** The labels of the place they are for. */
    readonly under = 0,
  ) {}

  private look(): void {
    const places = this.places;
    this.places = [];
    for (const [type, v, labels = 0] of places) if (isWithin(labels, this.under)) this.repeats.walk(type)?.(this, v);
  }

  /** Those that stand at `Text`. */
  get texts(): readonly string[] {
    this.look();
    return this.text;
  }

  numbersOf<K extends Kind>(of: K): readonly Numbers[K][] {
    this.look();
    return (this.numbers[of] ?? []) as readonly Numbers[K][];
  }

  of(type: rt.Type): readonly unknown[] {
    this.look();
    return this.typed[this.repeats.slot(type)] ?? [];
  }

  /** The numbers of one kind. */
  list(of: Kind): unknown[] {
    this.numbers[of] ??= [];
    return this.numbers[of];
  }

  /** The values of the type with this number. */
  at(slot: number): unknown[] {
    this.typed[slot] ??= [];
    return this.typed[slot];
  }

  /** A value alone, not what it holds. */
  add(type: rt.Type, v: unknown): void {
    this.repeats.add(type)(this, v);
  }
}
