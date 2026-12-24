// Values drawn from declared types, claims included: the engine's algorithm, step for step, so the same seed
// gives the same values.

import * as rt from "../../src/runtime/index.ts";
import type { Rng } from "./rng.ts";
import {
  type Digits,
  type Drawing,
  type Kind,
  type Known,
  type Mentioned,
  type Numbers,
  type Repeats,
  Sights,
  type Whole,
} from "./seen.ts";

/** Tries per value before a claim counts as unmet. */
export const TRIES = 400;

/** No value of a type was found. */
export class Exhausted extends Error {}

/** How many recursive types a drawn value nests before it takes the shortest way to its end. */
const NESTED = 5;

/** Which types can hold a value of a type that holds itself. */
export class Recursion {
  private readonly known = new Map<string, boolean>();
  private readonly variants: ReadonlyMap<string, readonly string[]>;

  /** `table`: each recursive type's qualified name, with the variants its smallest values are: none for a record. */
  constructor(table: Readonly<Record<string, readonly string[]>>) {
    this.variants = new Map(Object.entries(table));
  }

  /** The variants a value of the type ends by, when the type is recursive. */
  least(type: rt.RecordType<unknown> | rt.SumType<{ readonly kind: string }>): readonly string[] | undefined {
    return this.variants.get(type.qualified);
  }

  holds(type: rt.Type): boolean {
    let holds = this.known.get(type.key);
    if (holds === undefined) {
      holds = this.inside(type);
      this.known.set(type.key, holds);
    }
    return holds;
  }

  private inside(type: rt.Type): boolean {
    if (type instanceof rt.OptionType || type instanceof rt.ListType || type instanceof rt.SetType) {
      return this.holds(type.of);
    }
    if (type instanceof rt.MapType) return this.holds(type.keys) || this.holds(type.values);
    if (type instanceof rt.TupleType) return type.items.some((t) => this.holds(t));
    if (type instanceof rt.WhereType) return this.holds(type.base);
    if (type instanceof rt.AliasType) return this.holds(type.of);
    if (type instanceof rt.RecordType) {
      return this.least(type) !== undefined || type.fields.some((f) => this.holds(f.type));
    }
    if (type instanceof rt.SumType && !type.builtin) {
      return this.least(type) !== undefined || type.variants.some((v) => v.fields.some((f) => this.holds(f.type)));
    }
    return false;
  }
}

/** The most items a collection has, by how many collections and values of recursive types it is in. */
const MOST = [40, 8, 3];
/** The most further in. */
const DEEP = 2;

/** The most characters of a text drawn for its length. */
const LONGEST = 1000;

/** What every draw of a check leans on. */
export interface Source {
  readonly recursion: Recursion;
  readonly mentions: Mentioned;
  /** What the constants hold that the check mentions. */
  readonly constants: () => Sights;
  readonly repeats: Repeats;
}

/** The draws of one call, one start world, one run or one set of a law's parameters. */
export class Draw implements Digits {
  /** What was drawn so far. */
  private readonly drawn: Sights;
  /** The labels of the place that is filled. */
  private labels = 0;
  private left = NESTED;
  /** How many collections this is in. */
  private inside = 0;

  constructor(
    readonly rng: Rng,
    private readonly source: Source,
    /** The values in reach. */
    private readonly there: Sights = new Sights(source.repeats),
  ) {
    this.drawn = new Sights(source.repeats);
  }

  get mentions(): Mentioned {
    return this.source.mentions;
  }

  /** Whether a state of a start world stays as it is in the initial one. */
  keeps(): boolean {
    return this.rng.chance(1, 2);
  }

  /** A value of `type` for a place with these labels beside those around it. */
  at(type: rt.Type, labels = 0): unknown {
    return this.under(labels, () => this.value(type));
  }

  under<T>(labels: number, one: () => T): T {
    const around = this.labels;
    this.labels = around | labels;
    const v = one();
    this.labels = around;
    return v;
  }

  /** One that is there already or a fresh one, kept when it conforms, under the labels of the place that is filled. */
  value(type: rt.Type): unknown {
    const again = this.source.repeats.is(type);
    for (let i = 0; i < TRIES; i++) {
      // Inside a value of a recursive type one that can hold another is always fresh: each would nest what the last one
      // nests, and no count would end it.
      const taken =
        again && (this.left === NESTED || !this.source.recursion.holds(type)) ? this.again(type) : undefined;
      const v = taken === undefined ? this.base(type) : this.otherField(type, taken.value);
      if (type.conform(v) === undefined) {
        if (again) this.drawn.add(this.labels, type, v);
        return v;
      }
    }
    throw new Exhausted(`no value of \`${type.key}\` found in ${TRIES} tries`);
  }

  /** A value of `type` that is there already: in the world, drawn a moment ago, or a constant. */
  private again(type: rt.Type): { readonly value: unknown } | undefined {
    const rng = this.rng;
    const one = (values: readonly unknown[]) => (values.length === 0 ? undefined : { value: rng.pick(values) });
    const way = rng.below(8);
    if (way > 4) return undefined;
    if (way === 4) return one(this.source.constants().from(this.labels).of(type));
    const there = this.there.from(this.labels).of(type);
    if (way < 3 && there.length > 0) return one(there);
    const drawn = this.drawn.from(this.labels).of(type);
    if (way < 2 || drawn.length === 0) return undefined;
    return rng.chance(1, 2) ? { value: drawn.at(-1) } : one(drawn);
  }

  /**
   * A record that is there already, half of the time with one field drawn anew; any other value as it is. So is one
   * with a drawing: its fields say something of each other.
   */
  private otherField(type: rt.Type, v: unknown): unknown {
    if (!(type instanceof rt.RecordType) || type.fields.length === 0 || this.drawing(type) !== undefined) return v;
    if (this.rng.chance(1, 2)) return v;
    const field = this.rng.pick(type.fields);
    return this.fields({ ...(v as object) }, field ? [field] : [], this.source.recursion.least(type) !== undefined);
  }

  private base(type: rt.Type): unknown {
    const rng = this.rng;
    // Where no recursive type may nest any more, what could hold one stays empty.
    const end = this.left === 0 && this.source.recursion.holds(type);
    if (type instanceof rt.UnitType) return null;
    if (type instanceof rt.BoolType) return rng.chance(1, 2);
    if (type instanceof rt.IdType) return rng.between(1n, 9n);
    if (type instanceof rt.RangeType) return this.range(type, () => this.near("ints"));
    if (type instanceof rt.IntType) return this.int();
    if (type instanceof rt.TextType) return this.text();
    if (type instanceof rt.OptionType) return end || rng.chance(1, 3) ? rt.none : rt.some(this.value(type.of));
    if (type instanceof rt.ListType) {
      const one = () => this.value(type.of);
      return type.size === undefined ? this.items(end, one) : Array.from({ length: type.size }, one);
    }
    if (type instanceof rt.SetType) {
      return rt.OrdSet.of(
        type.of,
        this.items(end, () => this.value(type.of)),
      );
    }
    if (type instanceof rt.MapType) {
      return rt.OrdMap.of(
        type.keys,
        this.items(end, () => [this.value(type.keys), this.value(type.values)] as const),
      );
    }
    if (type instanceof rt.TupleType) return type.items.map((t) => this.value(t));
    if (type instanceof rt.WhereType) return this.drawing(type)?.fresh(type, this) ?? this.value(type.base);
    if (type instanceof rt.AliasType) return this.value(type.of);
    if (type instanceof rt.RecordType && this.drawing(type) === undefined) {
      return this.fields({}, type.fields, this.source.recursion.least(type) !== undefined);
    }
    if (type instanceof rt.SumType && !type.builtin) {
      const least = this.source.recursion.least(type);
      const open = end && least !== undefined ? type.variants.filter((v) => least.includes(v.name)) : type.variants;
      const v = rng.pick(open);
      return this.fields({ kind: v?.name ?? "" }, v?.fields ?? [], least !== undefined);
    }
    const drawing = this.drawing(type);
    if (drawing !== undefined) return drawing.fresh(type, this);
    throw new Exhausted(`no generator for \`${type.key}\``);
  }

  /** What draws a type that few programs have. */
  private drawing(type: rt.Type): Drawing | undefined {
    return this.source.repeats.drawings.find((d) => d.draws(type));
  }

  /** `into` with each field drawn; inside a recursive type one less may nest. */
  private fields(into: Record<string, unknown>, fields: readonly rt.Field[], recursive: boolean): unknown {
    const around = this.left;
    if (recursive) this.left = Math.max(around - 1, 0);
    for (const f of fields) into[f.prop] = this.at(f.type, f.labels);
    this.left = around;
    return into;
  }

  /** The items of one collection; none where it must end. */
  private items<T>(end: boolean, one: () => T): T[] {
    return end ? [] : this.enclosed(this.count(), one);
  }

  enclosed<T>(size: number, one: () => T): T[] {
    this.inside += 1;
    const items = Array.from({ length: size }, one);
    this.inside -= 1;
    return items;
  }

  count(): number {
    return this.size(MOST[this.inside + NESTED - this.left] ?? DEEP);
  }

  /** At most `LONGEST`, unless the least is more. */
  fitted(size: number, least: number, most: number): number {
    const last = Math.min(most, Math.max(least, LONGEST));
    const way = this.rng.below(8);
    return way === 0 ? least : way === 1 ? last : Math.min(Math.max(size, least), last);
  }

  /** Few most of the time, sometimes near a number the program mentions; at most `most`. */
  size(most: number): number {
    const rng = this.rng;
    const way = rng.below(16);
    if (way < 2) return 0;
    if (way < 5) return 1;
    if (way < 8) return 2;
    if (way < 10) return Math.min(3, most);
    if (way < 13) return Math.min(4 + rng.below(5), most);
    if (way === 13) return Math.min(9 + rng.below(32), most);
    const near = rng.pick(this.source.mentions.ints.filter((n) => 2n <= n && n <= BigInt(most)));
    return Math.min(near === undefined ? 4 + rng.below(5) : Number(near) + rng.below(3) - 1, most);
  }

  known<K extends Kind>(of: K): Numbers[K] | undefined {
    const mentioned: Known = this.source.mentions;
    const seen = [this.there, this.drawn].map((sights) => sights.from(this.labels).numbersOf(of));
    const from = [mentioned[of] ?? [], ...seen];
    const first = [0, 0, 1, 2][this.rng.below(4)] ?? 0;
    const numbers = [...from.slice(first), ...from.slice(0, first)].find((xs) => xs.length > 0);
    return numbers && this.rng.pick(numbers);
  }

  /** A number a program may treat in a way of its own: one that is known, one beside it, a multiple, a distance. */
  near(of: "ints" | "times"): bigint | undefined {
    const n = this.known(of);
    if (n === undefined) return undefined;
    const way = this.rng.below(8);
    const near =
      way === 0 ? n - (this.known(of) ?? 0n) : way === 1 ? n * this.rng.between(2n, 50n) : n + (BESIDE[way] ?? 0n);
    return rt.isInt(near) ? near : undefined;
  }

  /** A small number, one of any magnitude, one where a machine word breaks, one near a known one. */
  private int(): bigint {
    const rng = this.rng;
    const way = rng.below(16);
    if (way < 5) return rng.between(0n, 10n);
    if (way < 7) return rng.between(-10n, -1n);
    if (way === 7) return rng.between(11n, 100n);
    if (way < 10) return this.magnitude();
    if (way === 10) {
      const edge = (rng.pick(EDGES) ?? 0n) + rng.between(-1n, 1n);
      return rng.chance(1, 3) ? -edge : edge;
    }
    return this.near("ints") ?? this.magnitude();
  }

  /** Of a length in bits drawn first; one in four is negative. */
  magnitude(): bigint {
    const n = this.ofBits(63);
    return this.rng.chance(1, 4) ? -n : n;
  }

  /** A number above zero of at most `most` bits, each length as likely. */
  private ofBits(most: number): bigint {
    const top = 1n << BigInt(this.rng.below(most));
    return this.rng.between(top, 2n * top - 1n);
  }

  /** A number of a range: an end, one beside an end, one near a known one, one of any distance from the end closest to zero, or any. */
  range(of: Whole, near: () => bigint | undefined): bigint {
    const [lo, hi] = [of.lo, of.inclusive ? of.hi : of.hi - 1n];
    const way = this.rng.below(16);
    let n: bigint | undefined;
    if (way < 3) n = this.rng.pick([lo, hi, lo + 1n, hi - 1n]);
    else if (way < 7) n = near();
    else if (way < 10) {
      const away = this.ofBits(Math.min((hi - lo).toString(2).length, 126));
      n = hi <= 0n ? hi - away : (lo > 0n ? lo : 0n) + away;
    }
    return n !== undefined && lo <= n && n <= hi ? n : this.rng.between(lo, hi);
  }

  /** A word, printable ASCII, `MIX`, nothing, one of a length the program mentions, one it mentions, alone or between words, or one near a known one. */
  private text(): string {
    const rng = this.rng;
    const way = rng.below(16);
    if (way < 3) return this.word();
    if (way < 5) return joined(rng.below(13), () => String.fromCharCode(32 + rng.below(95)));
    if (way < 8) return joined(rng.below(9), () => rng.pick(MIX) ?? " ");
    if (way === 8) return "";
    if (way < 11) {
      const n = this.size(LONGEST);
      return this.word().repeat(n).slice(0, n);
    }
    if (way < 14) {
      const mentioned = rng.chance(1, 4) ? undefined : rng.pick(this.source.mentions.texts);
      const between = mentioned ?? rng.pick(SEPARATORS) ?? " ";
      const words = Array.from({ length: 1 + rng.below(4) }, () => (rng.chance(1, 3) ? "" : this.word()));
      return words.length === 1 ? between : words.join(between);
    }
    const there = this.there.from(this.labels).texts;
    const near = rng.pick(there.length > 0 ? there : this.drawn.from(this.labels).texts);
    return near === undefined ? this.word() : this.like(near);
  }

  knownText(fits: (text: string) => boolean): string | undefined {
    const way = this.rng.below(16);
    let known: readonly string[] = [];
    if (way < 3) known = this.source.mentions.texts;
    else if (way < 5) known = (way === 3 ? this.there : this.drawn).from(this.labels).texts;
    return this.rng.pick(known.filter(fits));
  }

  word(): string {
    return joined(1 + this.rng.below(8), () => WORD[this.rng.below(WORD.length)] ?? "a");
  }

  /** `t` with every ASCII letter in the other case, with one character more, or with one less. */
  private like(t: string): string {
    const way = this.rng.below(4);
    if (way < 2) return t.replace(/[a-zA-Z]/g, (c) => (c < "a" ? c.toLowerCase() : c.toUpperCase()));
    return way === 2 ? t + (this.rng.pick([" ", "a", "0"]) ?? " ") : [...t].slice(0, -1).join("");
  }
}

/** What is added to a known number, by the way it was drawn. */
const BESIDE = [0n, 0n, 0n, 0n, 0n, -1n, 1n, 1n];

function joined(n: number, one: () => string): string {
  return Array.from({ length: n }, one).join("");
}

/** Where a machine word or a double breaks. */
const EDGES: readonly bigint[] = [7n, 8n, 15n, 16n, 31n, 32n, 53n, 63n, 64n].map((n) => 1n << n);

const WORD = "abcdefghijklmnopqrstuvwxyz0123456789-ABZ";

/**
 * Unicode space, controls, astral characters, letters that change size or shape in another case, marks that join the
 * letter before them, and what a shell or a string literal reads as its own.
 */
export const MIX: readonly string[] = [
  ..."aZ \t\n\r\0",
  ...["é", "e", "\u0301", "ß", "İ", "Σ", "ς", "ǅ", "中", "😀", "👩", "\u200d", "\u3000", "\u0085", "\u00a0", "\u200b"],
  ...["\u2028", "\ufeff", "\u007f", "\u0001", '"', "'", "\\", "{", "}", "#", "-", "/", "%", "٣"],
];

const SEPARATORS = [" ", ",", "\n", "-", ".", "/", ":", ", "];
