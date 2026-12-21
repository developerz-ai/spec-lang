// Values drawn from declared types, claims included: the engine's algorithm, step for step, so the same seed
// gives the same values.

import * as rt from "../../src/runtime/index.ts";
import type { Rng } from "./rng.ts";

/** Tries per value before a claim counts as unmet. */
const TRIES = 400;

/** No value of a type was found. */
export class Exhausted extends Error {}

/** Values already in a world, by declared type: the keys of each `Map[K, V]` state, the elements of each `Set[K]`. */
export class Pools {
  private readonly pools = new Map<string, { readonly type: rt.Type; items: rt.OrdSet<unknown> }>();

  static of(states: readonly rt.Field[], worlds: Iterable<unknown>): Pools {
    const p = new Pools();
    for (const w of worlds) {
      for (const s of states) {
        const v = (w as Record<string, unknown>)[s.prop];
        if (s.type instanceof rt.MapType && v instanceof rt.OrdMap) p.add(s.type.keys, v.keys());
        else if (s.type instanceof rt.SetType && v instanceof rt.OrdSet) p.add(s.type.of, v.list());
      }
    }
    return p;
  }

  private add(type: rt.Type, values: readonly unknown[]): void {
    let pool = this.pools.get(type.key);
    if (pool === undefined) {
      pool = { type, items: rt.OrdSet.empty(type) };
      this.pools.set(type.key, pool);
    }
    for (const v of values) pool.items = pool.items.insert(v);
  }

  get(type: rt.Type): readonly unknown[] | undefined {
    const items = this.pools.get(type.key)?.items.list();
    return items === undefined || items.length === 0 ? undefined : items;
  }
}

const none = new Pools();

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

/** Draws values: a generator's numbers, the pools it may take from, and how deep a recursive value may still go. */
export class Draw {
  private left = NESTED;

  constructor(
    private readonly rng: Rng,
    private readonly recursion: Recursion,
    private readonly pools: Pools = none,
  ) {}

  /** A value of `type`: half the time, when a pool holds that type, one of the pool, else a fresh one; kept when it conforms. */
  value(type: rt.Type): unknown {
    for (let i = 0; i < TRIES; i++) {
      const pool = this.pools.get(type);
      const v = pool !== undefined && this.rng.chance(1, 2) ? this.rng.pick(pool) : this.base(type);
      if (type.conform(v) === undefined) return v;
    }
    throw new Exhausted(`no value of \`${type.key}\` found in ${TRIES} tries`);
  }

  private base(type: rt.Type): unknown {
    const rng = this.rng;
    // Where no recursive type may nest any more, what could hold one stays empty.
    const end = this.left === 0 && this.recursion.holds(type);
    const items = <T>(one: () => T): T[] => Array.from({ length: end ? 0 : rng.below(4) }, one);
    if (type instanceof rt.UnitType) return null;
    if (type instanceof rt.BoolType) return rng.chance(1, 2);
    if (type instanceof rt.RangeType) {
      const hi = type.inclusive ? type.hi : type.hi - 1n;
      if (rng.chance(1, 5)) return rng.chance(1, 2) ? type.lo : hi;
      return rng.between(type.lo, hi);
    }
    if (type instanceof rt.IntType) return int(rng);
    if (type instanceof rt.TextType) return text(rng);
    if (type instanceof rt.OptionType) return end || rng.chance(1, 3) ? rt.none : rt.some(this.value(type.of));
    if (type instanceof rt.ListType) return items(() => this.value(type.of));
    if (type instanceof rt.SetType) {
      return rt.OrdSet.of(
        type.of,
        items(() => this.value(type.of)),
      );
    }
    if (type instanceof rt.MapType) {
      return rt.OrdMap.of(
        type.keys,
        items(() => [this.value(type.keys), this.value(type.values)] as const),
      );
    }
    if (type instanceof rt.TupleType) return type.items.map((t) => this.value(t));
    if (type instanceof rt.WhereType) return this.value(type.base);
    if (type instanceof rt.AliasType) return this.value(type.of);
    if (type instanceof rt.RecordType) return this.fields({}, type.fields, this.recursion.least(type) !== undefined);
    if (type instanceof rt.SumType && !type.builtin) {
      const least = this.recursion.least(type);
      const open = end && least !== undefined ? type.variants.filter((v) => least.includes(v.name)) : type.variants;
      const v = rng.pick(open);
      return this.fields({ kind: v?.name ?? "" }, v?.fields ?? [], least !== undefined);
    }
    throw new Exhausted(`no generator for \`${type.key}\``);
  }

  /** `into` with each field drawn; inside a recursive type one less may nest. */
  private fields(into: Record<string, unknown>, fields: readonly rt.Field[], recursive: boolean): unknown {
    const around = this.left;
    if (recursive) this.left = Math.max(around - 1, 0);
    for (const f of fields) into[f.prop] = this.value(f.type);
    this.left = around;
    return into;
  }
}

/** Boundaries a machine word breaks at. */
const EDGES: readonly bigint[] = [
  0n,
  1n,
  -1n,
  2_147_483_647n,
  2_147_483_648n,
  9_007_199_254_740_992n,
  9_007_199_254_740_993n,
  9_223_372_036_854_775_807n,
  9_223_372_036_854_775_808n,
  -9_223_372_036_854_775_808n,
  18_446_744_073_709_551_616n,
];

/** Small numbers most of the time, then boundaries a machine word breaks at. */
function int(rng: Rng): bigint {
  const band = rng.below(100);
  if (band < 35) return rng.between(0n, 10n);
  if (band < 55) return rng.between(11n, 100n);
  if (band < 70) return rng.between(-10n, -1n);
  if (band < 80) return rng.pick(EDGES) ?? 0n;
  if (band < 90) return rng.between(101n, 1n << 62n);
  return -rng.between(11n, 1n << 62n);
}

const WORD = "abcdefghijklmnopqrstuvwxyz0123456789-";
const MIX = [
  "a",
  "Z",
  " ",
  "\t",
  "\n",
  "é",
  "ß",
  "中",
  "😀",
  "\u3000",
  "\u0085",
  "\u00a0",
  "\u200b",
  "\ufeff",
  "\u007f",
  "\u0001",
  '"',
  "\\",
  "{",
  "}",
  "#",
  "-",
];

/** Shell-safe words, printable ASCII, a mix with Unicode space, controls and astral characters, or empty. */
function text(rng: Rng): string {
  const draw = (n: number, one: () => string): string => {
    let s = "";
    for (let i = 0; i < n; i++) s += one();
    return s;
  };
  switch (rng.below(4)) {
    case 0:
      return draw(1 + rng.below(8), () => rng.pick([...WORD]) ?? "a");
    case 1:
      return draw(rng.below(13), () => String.fromCharCode(32 + rng.below(95)));
    case 2:
      return draw(rng.below(9), () => rng.pick(MIX) ?? "a");
    default:
      return "";
  }
}
