// The spec-lang runtime of the TypeScript printer: ranges over types that are not Int, and types with a size.

import { OrdMap, OrdSet } from "./collections.ts";
import { textSize } from "./text.ts";
import { once, Type } from "./types.ts";

/** `lo..=hi` or `lo..<hi` as a type: `40ms..=60ms`. */
export class BoundedType<T> extends Type<T> {
  readonly key: string;
  constructor(readonly range: RangeOf<T>) {
    super();
    this.key = keyOf(range);
  }
  compare(a: T, b: T): number {
    return this.range.of.compare(a, b);
  }
  show(v: T): string {
    return this.range.of.show(v);
  }
  override conform(v: T): string | undefined {
    if (this.range.has(v)) return this.range.of.conform(v);
    return `${this.show(v)} is not in ${this.range}`;
  }
  override bare(): Type {
    return this.range.of.bare();
  }
}

/** `lo..=hi` or `lo..<hi` as a value, over any type with an order. */
export class RangeOf<T> {
  constructor(
    readonly of: Type<T>,
    readonly lo: T,
    readonly hi: T,
    readonly inclusive: boolean,
  ) {}

  has(x: T): boolean {
    const toEnd = this.of.compare(x, this.hi);
    return this.of.compare(x, this.lo) >= 0 && (this.inclusive ? toEnd <= 0 : toEnd < 0);
  }

  toString(): string {
    return `${this.of.show(this.lo)}${this.inclusive ? "..=" : "..<"}${this.of.show(this.hi)}`;
  }
}

export class RangeOfType<T> extends Type<RangeOf<T>> {
  readonly key: string;
  constructor(readonly of: Type<T>) {
    super();
    this.key = `Range[${of.key}]`;
  }
  compare(a: RangeOf<T>, b: RangeOf<T>): number {
    return this.of.compare(a.lo, b.lo) || this.of.compare(a.hi, b.hi) || Number(a.inclusive) - Number(b.inclusive);
  }
  show(v: RangeOf<T>): string {
    return v.toString();
  }
}

type Sized = string | Uint8Array | readonly unknown[] | OrdSet<unknown> | OrdMap<unknown, unknown>;

/** `Text[1..=500]`, `Bytes[16]`: a size from `least` to `most`. */
export class SizedType<T extends Sized> extends Type<T> {
  readonly key: string;
  constructor(
    readonly of: Type<T>,
    readonly least: number,
    readonly most: number,
  ) {
    super();
    this.key = `${of.key}[${least}..=${most}]`;
  }
  compare(a: T, b: T): number {
    return this.of.compare(a, b);
  }
  show(v: T): string {
    return this.of.show(v);
  }
  override conform(v: T): string | undefined {
    const size = sizeOf(v);
    if (size < this.least || size > this.most) return `a size of ${size} is not in ${this.least}..=${this.most}`;
    return this.of.conform(v);
  }
  override bare(): Type {
    return this.of.bare();
  }
}

function sizeOf(v: Sized): number {
  if (typeof v === "string") return Number(textSize(v));
  return v instanceof OrdSet || v instanceof OrdMap ? Number(v.size) : v.length;
}

function keyOf<T>(range: RangeOf<T>): string {
  return `${range.of.key}(${range})`;
}

export function rangeOf<T>(of: Type<T>, lo: T, hi: T, inclusive: boolean): RangeOf<T> {
  return new RangeOf(of, lo, hi, inclusive);
}

export function between<T>(of: Type<T>, lo: T, hi: T, inclusive: boolean): BoundedType<T> {
  const range = new RangeOf(of, lo, hi, inclusive);
  return once(keyOf(range), () => new BoundedType(range));
}

export function ranges<T>(of: Type<T>): RangeOfType<T> {
  return once(`Range[${of.key}]`, () => new RangeOfType(of));
}

export function sized<T extends Sized>(of: Type<T>, least: number, most: number): SizedType<T> {
  return once(`${of.key}[${least}..=${most}]`, () => new SizedType(of, least, most));
}
