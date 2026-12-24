// The `cli` library's runtime for TypeScript (libs/cli/real/ts): the store of an app's world between runs.
// The file format, derived from the states' declared types alone. libs/cli/real/README.md says what each type is
// written as, for every language.

import * as rt from "../../../runtime/index.ts";
import { JournalType } from "./journal.ts";
import { isReadable, type Json } from "./json-reader.ts";
import type { StoreError } from "./store-error.ts";

/** A value the store cannot hold: an Int past 2^53, or one nested too deep. */
export class Full extends Error {}

/** Valid JSON that is no value of its type: why, and `at` which part of what was read. */
export class Unfit extends Error {
  constructor(
    why: string,
    readonly at = "",
  ) {
    super(why);
  }
}

/** What another app wrote, or another version of this one or of the format: a state more or less, a run of another task. */
export class OtherApp extends Error {
  constructor(readonly error: StoreError) {
    super(error);
  }
}

export function unfit(why: string, at?: string): never {
  throw new Unfit(why, at);
}

/** The largest magnitude of a stored Int: a store constraint, not a language rule. */
export const MAX_INT = 2n ** 53n;

/** The type as stored: an alias, a size or a claim stores as its base. */
export function baseOf(t: rt.Type): rt.Type {
  if (t instanceof rt.AliasType || t instanceof rt.SizedType) return baseOf(t.of);
  if (t instanceof rt.WhereType) return baseOf(t.base);
  return t;
}

/** Whether a value of the type can be `null`, so that `Some` of it has to say that it is there. */
export function isNullable(t: rt.Type): boolean {
  const b = baseOf(t);
  return b instanceof rt.OptionType || b instanceof rt.UnitType;
}

/** A whole number as `String` writes it. */
const WHOLE = /^(0|-?[1-9][0-9]*)$/;

// biome-ignore lint/suspicious/noControlCharactersInRegex: JSON requires these escaped.
const ESCAPE = /["\\\x00-\x1f]/g;

export function quote(s: string): string {
  return `"${s.replace(ESCAPE, (c) => (c === '"' || c === "\\" ? `\\${c}` : `\\u${c.charCodeAt(0).toString(16).padStart(4, "0")}`))}"`;
}

/** A map stored as the list of its records: its values are records whose first field holds the key. */
export function keyedRecords(t: rt.MapType<unknown, unknown>): rt.RecordType<unknown> | undefined {
  const v = baseOf(t.values);
  if (!(v instanceof rt.RecordType)) return undefined;
  const first = v.fields[0];
  return first !== undefined && first.type.key === t.keys.key ? v : undefined;
}

/** A store takes no `Int` that a reader of JSON may round: `whole` writes all its digits, for an answer. */
export type Digits = "stored" | "whole";

export function encode(t: rt.Type, v: unknown, digits: Digits = "stored"): string {
  const b = baseOf(t);
  const inner = (t: rt.Type, v: unknown) => encode(t, v, digits);
  if (isNumber(b)) {
    const n = v as bigint;
    if (digits === "stored" && (n > MAX_INT || n < -MAX_INT)) throw new Full();
    return String(n);
  }
  // Its nanoseconds have more digits than most readers of JSON keep of a number.
  if (b.key === "Time") return quote(String(v));
  if (rt.isWorded(b)) return quote(b.text(v));
  if (b instanceof rt.TextType) return quote(v as string);
  if (b instanceof rt.BoolType) return String(v);
  if (b instanceof rt.UnitType) return "null";
  if (b instanceof rt.OptionType) {
    const o = v as rt.Option<unknown>;
    if (o.kind !== "Some") return "null";
    return isNullable(b.of) ? `{"some":${inner(b.of, o.value)}}` : inner(b.of, o.value);
  }
  if (b instanceof rt.ListType) return `[${(v as readonly unknown[]).map((x) => inner(b.of, x)).join(",")}]`;
  if (b instanceof rt.SetType)
    return `[${(v as rt.OrdSet<unknown>)
      .list()
      .map((x) => inner(b.of, x))
      .join(",")}]`;
  if (b instanceof rt.TupleType) {
    return `[${(v as readonly unknown[]).map((x, i) => inner(b.items[i] ?? rt.anyType, x)).join(",")}]`;
  }
  if (b instanceof JournalType) return b.stored(v as Parameters<JournalType["stored"]>[0]);
  if (b instanceof rt.MapType) {
    const m = v as rt.OrdMap<unknown, unknown>;
    const records = keyedRecords(b);
    const first = records?.fields[0];
    if (records !== undefined && first !== undefined) {
      const keyed = [...m].every(([k, x]) => rt.equal(k, (x as Record<string, unknown>)[first.prop]));
      if (keyed)
        return `[${m
          .values()
          .map((x) => inner(records, x))
          .join(",")}]`;
    }
    return `[${[...m].map(([k, x]) => `[${inner(b.keys, k)},${inner(b.values, x)}]`).join(",")}]`;
  }
  if (b instanceof rt.RecordType) return fields(b.fields, v as Record<string, unknown>, digits);
  if (b instanceof rt.SumType) {
    const s = v as { readonly kind: string } & Record<string, unknown>;
    const variant = b.variantOf(s);
    if (variant === undefined || variant.fields.length === 0) return quote(s.kind);
    return `{${quote(s.kind)}:${fields(variant.fields, s, digits)}}`;
  }
  throw new Error(`a state of type ${t.key} has no stored form`);
}

function fields(fs: readonly rt.Field[], v: Record<string, unknown>, digits: Digits): string {
  return `{${fs.map((f) => `${quote(f.name)}:${encode(f.type, v[f.prop], digits)}`).join(",")}}`;
}

/** A type of whole numbers that JSON has as a number: `Int`, a range, `u8`, `Id[User]`. Any other is a text. */
function isNumber(t: rt.Type): boolean {
  return t instanceof rt.IntType || t instanceof rt.IdType || t instanceof rt.WordType;
}

/** How a value is read, and where it stands in what was read: `lines[2].sku`. */
export interface Reading {
  readonly at: string;
  /** From somebody who asks, and may leave out an `Option`: it is `none`. A store has every field. */
  readonly isAsked: boolean;
}

const STORE: Reading = { at: "", isAsked: false };

/** The value that `json` is, of a type; from somebody who asks its claims are checked too, each where it stands. */
export function decode(t: rt.Type, json: Json, from: Reading = STORE): unknown {
  const value = read(t, json, from);
  if (from.isAsked && t.conform(value) !== undefined) unfit(`expected ${wanted(t)}`, from.at);
  return value;
}

function read(t: rt.Type, json: Json, from: Reading): unknown {
  const b = baseOf(t);
  const no = (): never => unfit(`expected ${wanted(t)}`, from.at);
  if (isNumber(b)) {
    if (json.kind !== "number" || json.integer === undefined) return no();
    if (json.integer > MAX_INT || json.integer < -MAX_INT) unfit("an integer beyond 2^53", from.at);
    return json.integer;
  }
  if (b.key === "Time") return json.kind === "string" && WHOLE.test(json.value) ? BigInt(json.value) : no();
  if (rt.isWorded(b)) return (json.kind === "string" ? b.read(json.value) : undefined) ?? no();
  if (b instanceof rt.TextType) return json.kind === "string" ? json.value : no();
  if (b instanceof rt.BoolType) return json.kind === "bool" ? json.value : no();
  if (b instanceof rt.UnitType) return json.kind === "null" ? null : no();
  if (b instanceof rt.OptionType) {
    if (json.kind === "null") return rt.none;
    if (!isNullable(b.of)) return rt.some(decode(b.of, json, from));
    const some = json.kind === "object" && json.entries.size === 1 ? json.entries.get("some") : undefined;
    return some === undefined ? no() : rt.some(decode(b.of, some, from));
  }
  const item = (i: number): Reading => ({ ...from, at: `${from.at}[${i}]` });
  if (json.kind === "array" && b instanceof rt.ListType) return json.items.map((x, i) => decode(b.of, x, item(i)));
  if (json.kind === "array" && b instanceof rt.SetType) {
    const items = json.items.map((x, i) => decode(b.of, x, item(i)));
    const set = rt.OrdSet.of(b.of, items);
    if (set.list().length !== items.length) unfit("an element twice", from.at);
    return set;
  }
  if (json.kind === "array" && b instanceof rt.TupleType) {
    if (json.items.length !== b.items.length) return no();
    return json.items.map((x, i) => decode(b.items[i] ?? rt.anyType, x, item(i)));
  }
  if (b instanceof JournalType) return b.taken(json);
  if (json.kind === "array" && b instanceof rt.MapType) return map(b, json.items, from);
  if (json.kind === "object" && b instanceof rt.RecordType) return record(b.fields, json.entries, {}, from);
  if (b instanceof rt.SumType) {
    if (json.kind === "string") {
      const variant = b.variants[b.rank(json.value)];
      return variant === undefined || variant.fields.length > 0 ? no() : { kind: json.value };
    }
    if (json.kind === "object" && json.entries.size === 1) {
      const [[kind, inner]] = [...json.entries] as [[string, Json]];
      const variant = b.variants[b.rank(kind)];
      if (variant === undefined || variant.fields.length === 0 || inner.kind !== "object") return no();
      return record(variant.fields, inner.entries, { kind }, { ...from, at: under(from.at, kind) });
    }
  }
  return no();
}

const under = (at: string, name: string) => (at === "" ? name : `${at}.${name}`);

function record(
  fs: readonly rt.Field[],
  entries: ReadonlyMap<string, Json>,
  out: Record<string, unknown>,
  from: Reading,
): unknown {
  for (const name of entries.keys()) {
    if (!fs.some((f) => f.name === name)) unfit("no field of this record", under(from.at, name));
  }
  for (const f of fs) {
    const at = under(from.at, f.name);
    const json = entries.get(f.name);
    if (json === undefined && from.isAsked && baseOf(f.type) instanceof rt.OptionType) out[f.prop] = rt.none;
    else if (json === undefined) unfit(`missing: ${wanted(f.type)}`, at);
    else out[f.prop] = decode(f.type, json, { ...from, at });
  }
  return out;
}

function map(t: rt.MapType<unknown, unknown>, items: readonly Json[], from: Reading): rt.OrdMap<unknown, unknown> {
  const records = keyedRecords(t);
  const first = records?.fields[0];
  let m = rt.OrdMap.empty<unknown, unknown>(t.keys);
  for (const [i, item] of items.entries()) {
    const at = `${from.at}[${i}]`;
    let k: unknown;
    let v: unknown;
    if (item.kind === "object" && records !== undefined && first !== undefined) {
      v = decode(records, item, { ...from, at });
      k = (v as Record<string, unknown>)[first.prop];
    } else if (item.kind === "array" && item.items.length === 2) {
      const [kj, vj] = item.items as [Json, Json];
      k = decode(t.keys, kj, { ...from, at: `${at}[0]` });
      v = decode(t.values, vj, { ...from, at: `${at}[1]` });
    } else {
      unfit("not an entry", at);
    }
    if (m.has(k)) unfit("a key twice", at);
    m = m.set(k, v);
  }
  return m;
}

/** A type as whoever has to send a value of it reads it, its names taken apart: `Text where self.size > 0`. */
export function wanted(t: rt.Type): string {
  if (t instanceof rt.AliasType) return wanted(t.of);
  if (t instanceof rt.WhereType) return `${wanted(t.base)} where ${t.claim.text}`;
  if (t instanceof rt.RangeType) return `${t.lo}${t.inclusive ? "..=" : "..<"}${t.hi}`;
  if (t instanceof rt.OptionType) return `Option[${wanted(t.of)}]`;
  if (t instanceof rt.ListType) return `List[${wanted(t.of)}]`;
  if (t instanceof rt.SetType) return `Set[${wanted(t.of)}]`;
  if (t instanceof rt.SizedType) return `${wanted(t.of)}[${t.least === t.most ? t.least : `${t.least}..=${t.most}`}]`;
  if (t instanceof rt.MapType) return `Map[${wanted(t.keys)}, ${wanted(t.values)}]`;
  if (t instanceof rt.TupleType) return `(${t.items.map(wanted).join(", ")})`;
  if (t instanceof rt.MeasuredType && t.currency) return `Money[${t.unit}]`;
  // Not the module of what it is the id of.
  if (t instanceof rt.IdType) return t.key.replace(/\[.*\./, "[");
  if (t instanceof rt.SumType && t.variants.every((v) => v.fields.length === 0))
    return t.variants.map((v) => v.name).join(" | ");
  return t instanceof rt.RecordType || t instanceof rt.SumType ? t.name : t.key;
}

/** A state as stored: its name, unique among the app's states. */
export interface Stored<W> {
  readonly key: string;
  readonly state: rt.StateInfo<W>;
}

/** What the app stores, in file order: every state that is not a collection, then the collections. */
export function layout<W extends rt.Machine, V>(program: rt.Program<W, V>, app: rt.App<W>): readonly Stored<W>[] {
  const all = app.stored.flatMap(({ state, key }) =>
    program.states.filter((s) => s.name === state).map((s): Stored<W> => ({ key, state: s })),
  );
  return inOrder(all);
}

/** The states that are not a collection, then the collections. */
export function inOrder<W>(all: readonly Stored<W>[]): readonly Stored<W>[] {
  const collection = ({ state }: Stored<W>) => {
    const b = baseOf(state.type);
    return b instanceof rt.ListType || b instanceof rt.SetType || b instanceof rt.MapType;
  };
  return [...all.filter((s) => !collection(s)), ...all.filter(collection)];
}

/** What a store holds of a world, and how. */
export interface Form<W> {
  /** The world's bytes. Throws `Full` when a value does not fit. */
  encode(w: W): string;
  /** Sets the stored states of `w`; each value is checked against its declared type. */
  decode(json: Json, w: W): void;
}

/** The form of a store that holds these states alone. */
export function worldForm<W>(layout: readonly Stored<W>[]): Form<W> {
  return {
    encode: (w) => document(members(layout, w)),
    decode: (json, w) => setStates(named(layout, entriesOf(json)), w),
  };
}

/** The states of `w` as members of an object. */
export function members<W>(layout: readonly Stored<W>[], w: W): readonly string[] {
  const world = w as Record<string, unknown>;
  return layout.map((s) => `${quote(s.key)}:${encode(s.state.type, world[s.state.prop])}`);
}

/** The number of the format. */
const FORMAT = 1n;

export function document(members: readonly string[]): string {
  const text = `{${[`"version":${FORMAT}`, ...members].join(",")}}\n`;
  if (!isReadable(text)) throw new Full();
  return text;
}

/** What a document holds beside its version. */
export function entriesOf(json: Json): ReadonlyMap<string, Json> {
  if (json.kind !== "object") unfit("not an object");
  const held = new Map(json.entries);
  const version = held.get("version");
  if (version?.kind !== "number" || version.integer === undefined) unfit("no format");
  if (version.integer < FORMAT || version.integer > MAX_INT) unfit("no format");
  if (version.integer > FORMAT) {
    const why = `format ${version.integer}, and this program knows ${FORMAT}: build it with a later spec-lang`;
    throw new OtherApp(why as `format ${string}`);
  }
  held.delete("version");
  return held;
}

/** A state and what the document holds for it. */
export interface Read<W> extends Stored<W> {
  readonly json: Json;
}

/** Each state with its entry, before any look at a value: a name too many or too few is that of another app. */
export function named<W>(layout: readonly Stored<W>[], entries: ReadonlyMap<string, Json>): readonly Read<W>[] {
  const unknown = [...entries.keys()].find((k) => !layout.some((s) => s.key === k));
  if (unknown !== undefined) throw new OtherApp(`unreadable: unknown state ${quote(unknown)}`);
  return layout.map((s) => {
    const j = entries.get(s.key);
    if (j === undefined) throw new OtherApp(`unreadable: no state ${quote(s.key)}`);
    return { ...s, json: j };
  });
}

export function setStates<W>(read: readonly Read<W>[], w: W): void {
  for (const s of read) {
    const v = decode(s.state.type, s.json);
    if (s.state.type.conform(v) !== undefined) unfit(`${s.key} outside its type`);
    s.state.set(w, v);
  }
}
