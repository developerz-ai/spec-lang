// The spec-lang runtime of the TypeScript printer: types as values.
// A `Type` knows how to order, show and check (`conform`) a value of its type. The printer builds one per
// declared type and composes them where a value needs one (a Set's elements, a sort key, a checked parameter);
// a library's runtime reads their structure (a store codec, an argument parser, a foreign call).

import { OrdMap, OrdSet, type Range } from "./collections.ts";
import { Failure, Stop, stop } from "./failure.ts";
import { type Int, isInt } from "./int.ts";
import { compareText, quote } from "./text.ts";
import type { Option } from "./values.ts";

export abstract class Type<T = unknown> {
  /** Equal keys mean the same declared type: what a generator's pools are looked up by. */
  abstract readonly key: string;
  /** The value order: negative, zero or positive. */
  abstract compare(a: T, b: T): number;
  /** As spec-lang source, which `"{x}"` prints for anything but Text. */
  abstract show(v: T): string;
  /** Why `v` is not of this type, or undefined when it is: ranges and claims included. */
  conform(_v: T): string | undefined {
    return undefined;
  }
  /** The type of its values without what it claims of them: of `1..=3` it is `Int`. */
  bare(): Type {
    return this as unknown as Type;
  }
}

/** A type whose values a shell has as one word, as a literal writes them without its frame: `90s`, `2026-12-23`. */
export interface Worded<T = unknown> extends Type<T> {
  text(v: T): string;
  /** The value that a word is; undefined where no literal could write it. */
  read(word: string): T | undefined;
}

export function isWorded(t: Type): t is Worded {
  return "read" in t;
}

function sign(n: number): number {
  return n < 0 ? -1 : n > 0 ? 1 : 0;
}

export class UnitType extends Type<null> {
  readonly key = "()";
  compare(): number {
    return 0;
  }
  show(_v?: null): string {
    return "()";
  }
}

export class BoolType extends Type<boolean> {
  readonly key = "Bool";
  compare(a: boolean, b: boolean): number {
    return Number(a) - Number(b);
  }
  show(v: boolean): string {
    return v ? "true" : "false";
  }
}

/** A type whose values are whole numbers: `Int`, and every type stored as one. */
export abstract class WholeType extends Type<Int> {
  compare(a: Int, b: Int): number {
    return a < b ? -1 : a > b ? 1 : 0;
  }
  /** No result is too large; a number from outside the program can be. */
  override conform(v: Int): string | undefined {
    return isInt(v) ? undefined : `${v} does not fit an Int`;
  }
}

export class IntType extends WholeType {
  readonly key: string = "Int";
  show(v: Int): string {
    return v.toString();
  }
}

export class TextType extends Type<string> {
  readonly key: string = "Text";
  compare(a: string, b: string): number {
    return sign(compareText(a, b));
  }
  show(v: string): string {
    return quote(v);
  }
}

/** `lo..=hi` or `lo..<hi` as a type: an Int inside. */
export class RangeType extends IntType {
  override readonly key: string;
  constructor(
    readonly lo: Int,
    readonly hi: Int,
    readonly inclusive: boolean,
  ) {
    super();
    this.key = `Range(${lo},${hi},${inclusive})`;
  }
  override conform(v: Int): string | undefined {
    const inside = v >= this.lo && (this.inclusive ? v <= this.hi : v < this.hi);
    return inside ? undefined : `${v} is not in ${this.lo}${this.inclusive ? "..=" : "..<"}${this.hi}`;
  }
  override bare(): Type {
    return int as unknown as Type;
  }
}

/** What a `where` says of `self`. */
export class Claim<T> {
  constructor(
    /** Tells two claims apart. */
    readonly id: number,
    /** As written. */
    readonly text: string,
    private readonly body: (self: T) => boolean,
  ) {}
  /** Why the claim does not hold of `v`, which `type` shows, or undefined when it does. */
  broken(v: T, type: Type<T>): string | undefined {
    try {
      return this.body(v) ? undefined : `\`${this.text}\` is false for ${type.show(v)}`;
    } catch (e) {
      if (e instanceof Failure) return `the claim failed with ${e.failure}`;
      throw e;
    }
  }
}

/** `T where claim`: the base first, then the claim. */
export class WhereType<T> extends Type<T> {
  readonly key: string;
  constructor(
    readonly base: Type<T>,
    readonly claim: Claim<T>,
  ) {
    super();
    this.key = `Where(${base.key},${claim.id})`;
  }
  compare(a: T, b: T): number {
    return this.base.compare(a, b);
  }
  show(v: T): string {
    return this.base.show(v);
  }
  override conform(v: T): string | undefined {
    return this.base.conform(v) ?? this.claim.broken(v, this.base);
  }
  override bare(): Type {
    return this.base.bare();
  }
}

export class OptionType<T> extends Type<Option<T>> {
  readonly key: string;
  constructor(readonly of: Type<T>) {
    super();
    this.key = `Option[${of.key}]`;
  }
  compare(a: Option<T>, b: Option<T>): number {
    if (a.kind === "Some" && b.kind === "Some") return this.of.compare(a.value, b.value);
    return (a.kind === "Some" ? 0 : 1) - (b.kind === "Some" ? 0 : 1);
  }
  show(v: Option<T>): string {
    return v.kind === "Some" ? `Some(${this.of.show(v.value)})` : "none";
  }
  override conform(v: Option<T>): string | undefined {
    return v.kind === "Some" ? this.of.conform(v.value) : undefined;
  }
}

/** Values known to conform: they are immutable and claims read nothing else, so one check is enough. */
class Known {
  private readonly values = new WeakSet<object>();
  conform<T>(v: T, check: () => string | undefined): string | undefined {
    if (this.values.has(v as object)) return undefined;
    const why = check();
    if (why === undefined) this.values.add(v as object);
    return why;
  }
}

function compareItems<T>(t: (i: number) => Type<T>, a: readonly T[], b: readonly T[]): number {
  const n = Math.min(a.length, b.length);
  for (let i = 0; i < n; i++) {
    const d = t(i).compare(a[i] as T, b[i] as T);
    if (d !== 0) return d;
  }
  return sign(a.length - b.length);
}

function conformItems<T>(t: (i: number) => Type<T>, xs: Iterable<T>): string | undefined {
  let i = 0;
  for (const x of xs) {
    const why = t(i++).conform(x);
    if (why !== undefined) return why;
  }
  return undefined;
}

export class ListType<T> extends Type<readonly T[]> {
  readonly key: string;
  private readonly known = new Known();
  /** `size`: how many items an `Array[T, n]` has. */
  constructor(
    readonly of: Type<T>,
    readonly size?: number,
  ) {
    super();
    this.key = size === undefined ? `List[${of.key}]` : `Array[${of.key}, ${size}]`;
  }
  compare(a: readonly T[], b: readonly T[]): number {
    return compareItems(() => this.of, a, b);
  }
  show(v: readonly T[]): string {
    return `[${v.map((x) => this.of.show(x)).join(", ")}]`;
  }
  override conform(v: readonly T[]): string | undefined {
    return this.known.conform(v, () => conformItems(() => this.of, v));
  }
}

export class SetType<T> extends Type<OrdSet<T>> {
  readonly key: string;
  private readonly known = new Known();
  constructor(readonly of: Type<T>) {
    super();
    this.key = `Set[${of.key}]`;
  }
  compare(a: OrdSet<T>, b: OrdSet<T>): number {
    return compareItems(() => this.of, a.list(), b.list());
  }
  show(v: OrdSet<T>): string {
    return `Set(${v
      .list()
      .map((x) => this.of.show(x))
      .join(", ")})`;
  }
  override conform(v: OrdSet<T>): string | undefined {
    return this.known.conform(v, () => conformItems(() => this.of, v));
  }
}

export class MapType<K, V> extends Type<OrdMap<K, V>> {
  readonly key: string;
  private readonly known = new Known();
  constructor(
    readonly keys: Type<K>,
    readonly values: Type<V>,
  ) {
    super();
    this.key = `Map[${keys.key},${values.key}]`;
  }
  compare(a: OrdMap<K, V>, b: OrdMap<K, V>): number {
    const [xs, ys] = [[...a], [...b]];
    for (const [i, [k, v]] of xs.entries()) {
      const y = ys[i];
      if (y === undefined) return 1;
      const d = this.keys.compare(k, y[0]) || this.values.compare(v, y[1]);
      if (d !== 0) return d;
    }
    return sign(xs.length - ys.length);
  }
  show(v: OrdMap<K, V>): string {
    return `Map(${[...v].map(([k, x]) => `${this.keys.show(k)} -> ${this.values.show(x)}`).join(", ")})`;
  }
  override conform(v: OrdMap<K, V>): string | undefined {
    return this.known.conform(
      v,
      () => conformItems(() => this.keys, v.keys()) ?? conformItems(() => this.values, v.values()),
    );
  }
}

export class TupleType extends Type<readonly unknown[]> {
  readonly key: string;
  constructor(readonly items: readonly Type[]) {
    super();
    this.key = `(${items.map((t) => t.key).join(",")})`;
  }
  private at(i: number): Type {
    return this.items[i] ?? anyType;
  }
  compare(a: readonly unknown[], b: readonly unknown[]): number {
    return compareItems((i) => this.at(i), a, b);
  }
  show(v: readonly unknown[]): string {
    const items = v.map((x, i) => this.at(i).show(x));
    // `(2)` reads back as `2`.
    return items.length === 1 ? `(${items[0]},)` : `(${items.join(", ")})`;
  }
  override conform(v: readonly unknown[]): string | undefined {
    return conformItems((i) => this.at(i), v);
  }
}

/** One field of a record or a variant: its name in spec-lang, its property in TypeScript, its declared type. */
export interface Field {
  readonly name: string;
  readonly prop: string;
  readonly type: Type;
  /** Evaluated when the field is not given. */
  readonly default?: () => unknown;
  /** Who may see what is in it: 1 is `@pii`, 2 `@secret`, 3 both. */
  readonly labels?: number;
}

export function field(name: string, prop: string, type: Type, fallback?: () => unknown): Field {
  return fallback === undefined ? { name, prop, type } : { name, prop, type, default: fallback };
}

type Fields = Readonly<Record<string, unknown>>;

function showFields(fields: readonly Field[], v: Fields): string {
  return fields.map((f, i) => (i === 0 ? f.type.show(v[f.prop]) : `${f.name}: ${f.type.show(v[f.prop])}`)).join(", ");
}

function compareFields(fields: readonly Field[], a: Fields, b: Fields): number {
  for (const f of fields) {
    const d = f.type.compare(a[f.prop], b[f.prop]);
    if (d !== 0) return d;
  }
  return 0;
}

function conformFields(fields: readonly Field[], v: Fields): string | undefined {
  for (const f of fields) {
    const why = f.type.conform(v[f.prop]);
    if (why !== undefined) return `field \`${f.name}\`: ${why}`;
  }
  return undefined;
}

/** Fills absent fields with their defaults, then checks each, in order: a checked constructor. */
function build(fields: readonly Field[], args: readonly unknown[], into: Record<string, unknown>): void {
  fields.forEach((f, i) => {
    let v = args[i];
    if (v === undefined) {
      if (f.default === undefined) stop("E-RUNTIME", `missing field \`${f.name}\``);
      v = f.default();
    }
    const why = f.type.conform(v);
    if (why !== undefined) throw new ClaimBroken(`field \`${f.name}\``, why);
    into[f.prop] = v;
  });
}

let hides = false;

/** From here on no message says a value: the program has some with a label. */
export function hideValues(): void {
  hides = true;
}

/** Whether the program has values with a label. */
export function hidesValues(): boolean {
  return hides;
}

/** `text`, which says a value; where values are hidden, that there is one. */
export function said(text: string): string {
  return hides ? "not said, for the program has values with a label" : text;
}

/** A value broke its declared type (`E-CLAIM`): which one, and why. */
export class ClaimBroken extends Stop {
  constructor(what: string, why: string) {
    super("E-CLAIM", `${what}: ${said(why)}`);
  }
}

/** A declared type with a name: a record, a sum or an alias. Its structure is read on first use. */
abstract class Named<T> extends Type<T> {
  readonly key: string;
  constructor(
    /** `module.Name`, of an instance `module.Name[Int]`. */
    readonly qualified: string,
    /** As the source has it, which `show` writes. */
    readonly name: string = qualified.slice(qualified.lastIndexOf(".") + 1),
  ) {
    super();
    this.key = `Named(${qualified})`;
  }
}

export class RecordType<T> extends Named<T> {
  private readonly known = new Known();
  private cached: readonly Field[] | undefined;
  constructor(
    qualified: string,
    private readonly declare: () => readonly Field[],
    name?: string,
  ) {
    super(qualified, name);
  }
  get fields(): readonly Field[] {
    this.cached ??= this.declare();
    return this.cached;
  }
  /** `Name(args)`: `undefined` takes the field's default; each field is checked. */
  make(args: readonly unknown[]): T {
    const out: Record<string, unknown> = {};
    build(this.fields, args, out);
    return out as T;
  }
  /** `r.with(f: v)`: a copy with fields changed, each checked. */
  with(r: T, changes: Readonly<Partial<T>>): T {
    const out: Record<string, unknown> = { ...(r as Fields) };
    for (const [prop, v] of Object.entries(changes)) {
      const f = this.fields.find((x) => x.prop === prop);
      const why = f?.type.conform(v);
      if (f !== undefined && why !== undefined) throw new ClaimBroken(`field \`${f.name}\``, why);
      out[prop] = v;
    }
    return out as T;
  }
  compare(a: T, b: T): number {
    return compareFields(this.fields, a as Fields, b as Fields);
  }
  show(v: T): string {
    return `${this.name}(${showFields(this.fields, v as Fields)})`;
  }
  override conform(v: T): string | undefined {
    return this.known.conform(v, () => conformFields(this.fields, v as Fields));
  }
}

export interface Variant {
  readonly name: string;
  readonly fields: readonly Field[];
}

export function variant(name: string, fields: readonly Field[] = []): Variant {
  return { name, fields };
}

/** A sum: values are `{ kind: "<variant>", ...fields }`. */
export class SumType<T extends { readonly kind: string }> extends Named<T> {
  private cached: readonly Variant[] | undefined;
  private index: ReadonlyMap<string, number> | undefined;
  /** The one value of each variant without fields. */
  private readonly plain = new Map<string, T>();
  constructor(
    qualified: string,
    private readonly declare: () => readonly Variant[],
    /** `Option` and `Result`: declared by the language; their payload is checked where they are used. */
    readonly builtin = false,
    name?: string,
  ) {
    super(qualified, name);
  }
  get variants(): readonly Variant[] {
    this.cached ??= this.declare();
    return this.cached;
  }
  /** The variant's position in the declaration: the value order of a sum. */
  rank(kind: string): number {
    this.index ??= new Map(this.variants.map((v, i) => [v.name, i]));
    return this.index.get(kind) ?? -1;
  }
  variantOf(v: T): Variant | undefined {
    return this.variants[this.rank(v.kind)];
  }
  make(kind: string, args: readonly unknown[] = []): T {
    const plain = this.plain.get(kind);
    if (plain !== undefined) return plain;
    const fields = this.variants[this.rank(kind)]?.fields ?? [];
    const out: Record<string, unknown> = { kind };
    build(fields, args, out);
    if (fields.length === 0) this.plain.set(kind, out as T);
    return out as T;
  }
  compare(a: T, b: T): number {
    const d = this.rank(a.kind) - this.rank(b.kind);
    if (d !== 0) return sign(d);
    return compareFields(this.variantOf(a)?.fields ?? [], a as Fields, b as Fields);
  }
  show(v: T): string {
    const fields = this.variantOf(v)?.fields ?? [];
    return fields.length === 0 ? v.kind : `${v.kind}(${showFields(fields, v as unknown as Fields)})`;
  }
  override conform(v: T): string | undefined {
    if (this.builtin) return undefined;
    const variant = this.variantOf(v);
    if (variant === undefined) return `${v.kind} is not a declared variant`;
    return conformFields(variant.fields, v as unknown as Fields);
  }
}

/** `type Title = Text where is_title(self)`: a value of the base that conforms. */
export class AliasType<T> extends Named<T> {
  private cached: Type<T> | undefined;
  constructor(
    qualified: string,
    private readonly declare: () => Type<T>,
    name?: string,
  ) {
    super(qualified, name);
  }
  get of(): Type<T> {
    this.cached ??= this.declare();
    return this.cached;
  }
  compare(a: T, b: T): number {
    return this.of.compare(a, b);
  }
  show(v: T): string {
    return this.of.show(v);
  }
  override conform(v: T): string | undefined {
    return this.of.conform(v);
  }
  override bare(): Type {
    return this.of.bare();
  }
}

/** A value whose type the program does not state where it is shown: a failure's data, a reply's value. */
class AnyType extends Type {
  readonly key = "?";
  compare(a: unknown, b: unknown): number {
    return compareAny(a, b);
  }
  show(v: unknown): string {
    return showAny(v);
  }
}

export const anyType: Type = new AnyType();

/** Values of different kinds order by kind, in this order. */
function kindRank(v: unknown): number {
  if (v === null) return 0;
  if (typeof v === "boolean") return 1;
  if (typeof v === "bigint") return 2;
  if (typeof v === "string") return 3;
  if (Array.isArray(v)) return 4;
  if (v instanceof OrdSet) return 5;
  if (v instanceof OrdMap) return 6;
  return 7;
}

/** Order without a type: only for values the program cannot type (a reply's payload nothing recorded). */
export function compareAny(a: unknown, b: unknown): number {
  if (typeof a === "bigint" && typeof b === "bigint") return a < b ? -1 : a > b ? 1 : 0;
  if (typeof a === "string" && typeof b === "string") return sign(compareText(a, b));
  if (typeof a === "boolean" && typeof b === "boolean") return Number(a) - Number(b);
  if (kindRank(a) !== kindRank(b)) return sign(kindRank(a) - kindRank(b));
  if (Array.isArray(a) && Array.isArray(b)) return compareItems(() => anyType, a, b);
  if (a instanceof OrdSet && b instanceof OrdSet) return compareItems(() => anyType, a.list(), b.list());
  if (typeof a === "object" && a !== null && typeof b === "object" && b !== null) {
    return compareItems(() => anyType, Object.values(a), Object.values(b));
  }
  return 0;
}

/** As spec-lang source without a type: exact for Int, Text, Bool, `()`, lists and options. */
export function showAny(v: unknown): string {
  if (v === null) return "()";
  if (typeof v === "bigint" || typeof v === "boolean") return String(v);
  if (typeof v === "string") return quote(v);
  if (Array.isArray(v)) return `[${v.map(showAny).join(", ")}]`;
  if (v instanceof OrdSet) return `Set(${v.list().map(showAny).join(", ")})`;
  if (v instanceof OrdMap) return `Map(${[...v].map(([k, x]) => `${showAny(k)} -> ${showAny(x)}`).join(", ")})`;
  if (typeof v === "object" && "kind" in v) {
    const { kind, ...rest } = v as { kind: string };
    const fields = Object.values(rest);
    return fields.length === 0 ? kind : `${kind}(${fields.map(showAny).join(", ")})`;
  }
  return String(v);
}

export class RangeValueType extends Type<Range> {
  readonly key = "Range";
  compare(a: Range, b: Range): number {
    return compareAny([a.lo, a.hi, a.inclusive], [b.lo, b.hi, b.inclusive]);
  }
  show(v: Range): string {
    return `${v.lo}${v.inclusive ? "..=" : "..<"}${v.hi}`;
  }
}

/** A function value: never compared or shown by a program that checks. */
export class FuncType extends Type<unknown> {
  readonly key = "Func";
  compare(): number {
    return 0;
  }
  show(): string {
    return "<function>";
  }
}

export const unit = new UnitType();
export const bool = new BoolType();
export const int = new IntType();
export const text = new TextType();
export const rangeValue = new RangeValueType();
export const func = new FuncType();

/** Composite types are made once per element type, so equal types are one object. */
const made = new Map<string, Type>();

export function once<T extends Type>(key: string, make: () => T): T {
  let t = made.get(key);
  if (t === undefined) {
    t = make();
    made.set(key, t);
  }
  return t as T;
}

export function list<T>(of: Type<T>): ListType<T> {
  return once(`List[${of.key}]`, () => new ListType(of));
}

export function array<T>(of: Type<T>, size: number): ListType<T> {
  return once(`Array[${of.key}, ${size}]`, () => new ListType(of, size));
}

export function set<T>(of: Type<T>): SetType<T> {
  return once(`Set[${of.key}]`, () => new SetType(of));
}

export function map<K, V>(keys: Type<K>, values: Type<V>): MapType<K, V> {
  return once(`Map[${keys.key},${values.key}]`, () => new MapType(keys, values));
}

export function option<T>(of: Type<T>): OptionType<T> {
  return once(`Option[${of.key}]`, () => new OptionType(of));
}

/** The values of a tuple of these types. */
type Values<T extends readonly Type<never>[]> = {
  readonly [K in keyof T]: T[K] extends Type<infer V> ? V : never;
};

export function tuple<T extends readonly Type<never>[]>(...items: T): Type<Values<T>> {
  const types = items as unknown as readonly Type[];
  const made = once(`(${types.map((t) => t.key).join(",")})`, () => new TupleType(types));
  return made as unknown as Type<Values<T>>;
}

export function inRange(lo: Int, hi: Int, inclusive: boolean): RangeType {
  return once(`Range(${lo},${hi},${inclusive})`, () => new RangeType(lo, hi, inclusive));
}

/** A claim, of the program's claims the one numbered `id`. */
export function claim<T>(id: number, text: string, body: (self: T) => boolean): Claim<T> {
  return new Claim(id, text, body);
}

/** `base where claim`. */
export function where<T>(base: Type<T>, claim: Claim<T>): WhereType<T> {
  return once(`Where(${base.key},${claim.id})`, () => new WhereType(base, claim));
}

export function record<T>(qualified: string, fields: () => readonly Field[], name?: string): RecordType<T> {
  return new RecordType(qualified, fields, name);
}

export function oneOf<T extends { readonly kind: string }>(
  qualified: string,
  variants: () => readonly Variant[],
  name?: string,
): SumType<T> {
  return new SumType(qualified, variants, false, name);
}

export function alias<T>(qualified: string, of: () => Type<T>, name?: string): AliasType<T> {
  return new AliasType(qualified, of, name);
}

/** The value, when it conforms to `type`; else evaluation stops (`E-CLAIM`). */
export function check<T>(type: Type<T>, v: T, what = "the value"): T {
  const why = type.conform(v);
  if (why !== undefined) throw new ClaimBroken(what, why);
  return v;
}

/** The value, when the claim holds of it: asked of what is around a changed part, whose own type has said yes. */
export function keep<T>(claim: Claim<T>, v: T): T {
  const why = claim.broken(v, anyType);
  if (why !== undefined) throw new ClaimBroken("the value", why);
  return v;
}

/** Arguments already evaluated, each checked in order. */
export function checked<A extends readonly unknown[]>(types: readonly Type[], args: A): A {
  types.forEach((t, i) => {
    check(t, args[i]);
  });
  return args;
}

/** A field of a sum value by name; a variant without it stops (`E-TYPE-MISMATCH`). */
export function fieldOf<T>(v: { readonly kind: string }, prop: string): T {
  if (!Object.hasOwn(v, prop)) stop("E-TYPE-MISMATCH", `${v.kind} has no \`${prop}\``);
  return (v as unknown as Record<string, T>)[prop] as T;
}

/** A `match` none of whose arms matches. */
export function noMatch(): never {
  return stop("E-RUNTIME", "no arm matches");
}

/** The end of a body that every path has left before. */
export function unreachable(): never {
  return stop("E-RUNTIME", "the end of a body that has a value");
}

/** A constant: computed once, on first use. */
export function lazy<T>(make: () => T): () => T {
  let done = false;
  let value: T | undefined;
  return () => {
    if (!done) {
      value = make();
      done = true;
    }
    return value as T;
  };
}

/** The order of `type` as a comparator. */
export function order<T>(type: Type<T>): (a: T, b: T) => number {
  return (a, b) => type.compare(a, b);
}
