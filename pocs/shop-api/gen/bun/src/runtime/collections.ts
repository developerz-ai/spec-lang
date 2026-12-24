// The spec-lang runtime of the TypeScript printer: `Set`, `Map` and ranges.
// A Set and a Map are immutable values kept in ascending value order, so they iterate the way the language says and
// two equal ones list equal items. Every change gives a new one.

import { missing, stop } from "./failure.ts";
import { type Int, sub } from "./int.ts";
import type { Type } from "./types.ts";
import { none, type Option, some } from "./values.ts";

/** The most items a run holds. */
const RUN = 128;

/** A place among the items: run `run`, position `at`; `found` when the item there is the one looked for. */
interface Place {
  readonly run: number;
  readonly at: number;
  readonly found: boolean;
}

/**
 * Items in ascending order, without repeats, kept in runs of at most `RUN`: a change copies one run and the list of
 * runs, never every item.
 */
class Items<T> {
  static readonly none = new Items<never>([], 0);
  private flat: readonly T[] | undefined;

  private constructor(
    private readonly runs: readonly (readonly T[])[],
    readonly size: number,
  ) {}

  /** `items` ascend already. */
  static of<T>(items: readonly T[]): Items<T> {
    const runs: (readonly T[])[] = [];
    for (let i = 0; i < items.length; i += RUN) runs.push(items.slice(i, i + RUN));
    return new Items(runs, items.length);
  }

  /** Every item, ascending. */
  list(): readonly T[] {
    this.flat ??= this.runs.length === 1 ? (this.runs[0] as readonly T[]) : this.runs.flat();
    return this.flat;
  }

  /** Where the item is for which `order` gives 0; it is negative for the items before it. */
  find(order: (item: T) => number): Place {
    // In the last run, unless one before it ends at the item or after it.
    let run = 0;
    for (let end = this.runs.length - 1; run < end; ) {
      const mid = (run + end) >> 1;
      if (order((this.runs[mid] as readonly T[]).at(-1) as T) < 0) run = mid + 1;
      else end = mid;
    }
    const items = this.runs[run] ?? [];
    let at = 0;
    for (let end = items.length; at < end; ) {
      const mid = (at + end) >> 1;
      const d = order(items[mid] as T);
      if (d === 0) return { run, at: mid, found: true };
      if (d < 0) at = mid + 1;
      else end = mid;
    }
    return { run, at, found: false };
  }

  at(p: Place): T {
    return this.runs[p.run]?.[p.at] as T;
  }

  /** The items with `item` at a place: instead of the one found there, or before what follows. */
  put(p: Place, item: T): Items<T> {
    const run = this.runs[p.run] ?? [];
    if (p.found) return new Items(this.runs.with(p.run, run.with(p.at, item)), this.size);
    const longer = run.toSpliced(p.at, 0, item);
    const half = longer.length >> 1;
    const parts = longer.length > RUN ? [longer.slice(0, half), longer.slice(half)] : [longer];
    return new Items(this.runs.toSpliced(p.run, 1, ...parts), this.size + 1);
  }

  /** The items without the one found at a place. A run that gets short joins the next. */
  without(p: Place): Items<T> {
    const shorter = (this.runs[p.run] ?? []).toSpliced(p.at, 1);
    const next = this.runs[p.run + 1] ?? [];
    if (next.length > 0 && shorter.length + next.length <= RUN / 2) {
      return new Items(this.runs.toSpliced(p.run, 2, [...shorter, ...next]), this.size - 1);
    }
    return new Items(this.runs.toSpliced(p.run, 1, ...(shorter.length > 0 ? [shorter] : [])), this.size - 1);
  }
}

export class OrdSet<T> implements Iterable<T> {
  private constructor(
    readonly type: Type<T>,
    private readonly items: Items<T>,
  ) {}

  static empty<T>(type: Type<T>): OrdSet<T> {
    return new OrdSet<T>(type, Items.none);
  }

  /** The set of the items: one of each, ascending. */
  static of<T>(type: Type<T>, items: Iterable<T>): OrdSet<T> {
    const sorted = [...items].sort((a, b) => type.compare(a, b));
    const distinct = sorted.filter((x, i) => i === 0 || type.compare(sorted[i - 1] as T, x) !== 0);
    return new OrdSet(type, Items.of(distinct));
  }

  [Symbol.iterator](): Iterator<T> {
    return this.list()[Symbol.iterator]();
  }

  get size(): Int {
    return BigInt(this.items.size);
  }

  private find(x: T): Place {
    return this.items.find((y) => this.type.compare(y, x));
  }

  has(x: T): boolean {
    return this.find(x).found;
  }

  insert(x: T): OrdSet<T> {
    const place = this.find(x);
    return place.found ? this : new OrdSet(this.type, this.items.put(place, x));
  }

  remove(x: T): OrdSet<T> {
    const place = this.find(x);
    return place.found ? new OrdSet(this.type, this.items.without(place)) : this;
  }

  union(other: OrdSet<T>): OrdSet<T> {
    return OrdSet.of(this.type, [...this.list(), ...other.list()]);
  }

  difference(other: OrdSet<T>): OrdSet<T> {
    return new OrdSet(this.type, Items.of(this.list().filter((x) => !other.has(x))));
  }

  /** The elements in ascending order. */
  list(): readonly T[] {
    return this.items.list();
  }
}

type Entry<K, V> = readonly [K, V];

export class OrdMap<K, V> implements Iterable<Entry<K, V>> {
  private keyList: readonly K[] | undefined;
  private valueList: readonly V[] | undefined;

  private constructor(
    readonly keyType: Type<K>,
    private readonly items: Items<Entry<K, V>>,
  ) {}

  static empty<K, V>(keyType: Type<K>): OrdMap<K, V> {
    return new OrdMap<K, V>(keyType, Items.none);
  }

  /** Entries left to right; a later equal key replaces an earlier one. */
  static of<K, V>(keyType: Type<K>, entries: Iterable<Entry<K, V>>): OrdMap<K, V> {
    let m = OrdMap.empty<K, V>(keyType);
    for (const [k, v] of entries) m = m.set(k, v);
    return m;
  }

  [Symbol.iterator](): Iterator<Entry<K, V>> {
    return this.items.list()[Symbol.iterator]();
  }

  get size(): Int {
    return BigInt(this.items.size);
  }

  private find(k: K): Place {
    return this.items.find(([key]) => this.keyType.compare(key, k));
  }

  has(k: K): boolean {
    return this.find(k).found;
  }

  get(k: K): Option<V> {
    const place = this.find(k);
    return place.found ? some(this.items.at(place)[1]) : none;
  }

  /** `m[k]`: the value at `k`; an absent key fails `Missing`. */
  at(k: K): V {
    const place = this.find(k);
    return place.found ? this.items.at(place)[1] : missing();
  }

  /** `m[k] = v`: adds or replaces. */
  set(k: K, v: V): OrdMap<K, V> {
    const place = this.find(k);
    const key = place.found ? this.items.at(place)[0] : k;
    return new OrdMap(this.keyType, this.items.put(place, [key, v]));
  }

  /** The map with what `change` makes of the value at `k`; an absent key fails `Missing`. */
  update(k: K, change: (v: V) => V): OrdMap<K, V> {
    const place = this.find(k);
    if (!place.found) return missing();
    const [key, v] = this.items.at(place);
    return new OrdMap(this.keyType, this.items.put(place, [key, change(v)]));
  }

  remove(k: K): OrdMap<K, V> {
    const place = this.find(k);
    return place.found ? new OrdMap(this.keyType, this.items.without(place)) : this;
  }

  /** Each key with its value as a record, keys ascending. */
  entries(): readonly { readonly key: K; readonly value: V }[] {
    return this.items.list().map(([key, value]) => ({ key, value }));
  }

  /** Keys ascending. */
  keys(): readonly K[] {
    this.keyList ??= this.items.list().map(([k]) => k);
    return this.keyList;
  }

  /** Values in ascending key order. */
  values(): readonly V[] {
    this.valueList ??= this.items.list().map(([, v]) => v);
    return this.valueList;
  }
}

/** `lo..=hi` or `lo..<hi` as a value. */
export class Range {
  constructor(
    readonly lo: Int,
    readonly hi: Int,
    readonly inclusive: boolean,
  ) {}

  has(n: Int): boolean {
    return n >= this.lo && (this.inclusive ? n <= this.hi : n < this.hi);
  }

  /** How many numbers there are in it. */
  get size(): Int {
    return this.hi < this.lo ? 0n : sub(this.hi, this.lo - (this.inclusive ? 1n : 0n));
  }

  /** The numbers ascending; more than ten million stops. */
  list(): readonly Int[] {
    const end = this.inclusive ? this.hi : this.hi - 1n;
    if (end - this.lo > 10_000_000n) stop("E-RUNTIME", "a range of more than ten million numbers");
    const out: Int[] = [];
    for (let n = this.lo; n <= end; n++) out.push(n);
    return out;
  }
}
