// The `cli` library's runtime for TypeScript (libs/cli/real/ts): the store of an app's world between runs.
// The file format, derived from the states' declared types alone. libs/cli/real/README.md says what each type is
// written as, for every language.

import * as rt from "../../../runtime/index.ts";
import { isReadable, type Json } from "./json-reader.ts";
import type { StoreError } from "./store-error.ts";

/** A value the store cannot hold: an Int past 2^53, or one nested too deep. */
export class Full extends Error {}

/** Valid JSON that is not a world of this program. */
export class Unfit extends Error {}

/** What another app wrote, or another version of this one: a state more or less, or a run of another task. */
export class OtherApp extends Error {
  constructor(readonly error: StoreError) {
    super(error);
  }
}

export function unfit(why: string): never {
  throw new Unfit(why);
}

/** The largest magnitude of a stored Int: a store constraint, not a language rule. */
export const MAX_INT = 2n ** 53n;

/** The type as stored: an alias or a claim stores as its base. */
function base(t: rt.Type): rt.Type {
  if (t instanceof rt.AliasType) return base(t.of);
  if (t instanceof rt.WhereType) return base(t.base);
  return t;
}

/** Whether a value of the type can be `null`, so that `Some` of it has to say that it is there. */
function nullable(t: rt.Type): boolean {
  const b = base(t);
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
function keyedRecords(t: rt.MapType<unknown, unknown>): rt.RecordType<unknown> | undefined {
  const v = base(t.values);
  if (!(v instanceof rt.RecordType)) return undefined;
  const first = v.fields[0];
  return first !== undefined && first.type.key === t.keys.key ? v : undefined;
}

export function encode(t: rt.Type, v: unknown): string {
  const b = base(t);
  if (b instanceof rt.IntType) {
    const n = v as bigint;
    if (n > MAX_INT || n < -MAX_INT) throw new Full();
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
    return nullable(b.of) ? `{"some":${encode(b.of, o.value)}}` : encode(b.of, o.value);
  }
  if (b instanceof rt.ListType) return `[${(v as readonly unknown[]).map((x) => encode(b.of, x)).join(",")}]`;
  if (b instanceof rt.SetType)
    return `[${(v as rt.OrdSet<unknown>)
      .list()
      .map((x) => encode(b.of, x))
      .join(",")}]`;
  if (b instanceof rt.TupleType) {
    return `[${(v as readonly unknown[]).map((x, i) => encode(b.items[i] ?? rt.anyType, x)).join(",")}]`;
  }
  if (b instanceof rt.MapType) {
    const m = v as rt.OrdMap<unknown, unknown>;
    const records = keyedRecords(b);
    const first = records?.fields[0];
    if (records !== undefined && first !== undefined) {
      const keyed = [...m].every(([k, x]) => rt.equal(k, (x as Record<string, unknown>)[first.prop]));
      if (keyed)
        return `[${m
          .values()
          .map((x) => encode(records, x))
          .join(",")}]`;
    }
    return `[${[...m].map(([k, x]) => `[${encode(b.keys, k)},${encode(b.values, x)}]`).join(",")}]`;
  }
  if (b instanceof rt.RecordType) return fields(b.fields, v as Record<string, unknown>);
  if (b instanceof rt.SumType) {
    const s = v as { readonly kind: string } & Record<string, unknown>;
    const variant = b.variantOf(s);
    if (variant === undefined || variant.fields.length === 0) return quote(s.kind);
    return `{${quote(s.kind)}:${fields(variant.fields, s)}}`;
  }
  throw new Error(`a state of type ${t.key} has no stored form`);
}

function fields(fs: readonly rt.Field[], v: Record<string, unknown>): string {
  return `{${fs.map((f) => `${quote(f.name)}:${encode(f.type, v[f.prop])}`).join(",")}}`;
}

export function decode(t: rt.Type, json: Json): unknown {
  const b = base(t);
  if (b instanceof rt.IntType) {
    if (json.kind !== "number" || json.integer === undefined) unfit("not an integer");
    if (json.integer > MAX_INT || json.integer < -MAX_INT) unfit("integer out of range");
    return json.integer;
  }
  if (b.key === "Time")
    return json.kind === "string" && WHOLE.test(json.value) ? BigInt(json.value) : unfit("not a time");
  if (rt.isWorded(b)) return (json.kind === "string" ? b.read(json.value) : undefined) ?? unfit(`not a ${b.key}`);
  if (b instanceof rt.TextType) return json.kind === "string" ? json.value : unfit("not a string");
  if (b instanceof rt.BoolType) return json.kind === "bool" ? json.value : unfit("not a boolean");
  if (b instanceof rt.UnitType) return json.kind === "null" ? null : unfit("not null");
  if (b instanceof rt.OptionType) {
    if (json.kind === "null") return rt.none;
    if (!nullable(b.of)) return rt.some(decode(b.of, json));
    const some = json.kind === "object" && json.entries.size === 1 ? json.entries.get("some") : undefined;
    return some === undefined ? unfit("not an Option") : rt.some(decode(b.of, some));
  }
  if (json.kind === "array" && b instanceof rt.ListType) return json.items.map((x) => decode(b.of, x));
  if (json.kind === "array" && b instanceof rt.SetType) {
    const items = json.items.map((x) => decode(b.of, x));
    const set = rt.OrdSet.of(b.of, items);
    if (set.list().length !== items.length) unfit("an element twice");
    return set;
  }
  if (json.kind === "array" && b instanceof rt.TupleType) {
    if (json.items.length !== b.items.length) unfit("a tuple of another size");
    return json.items.map((x, i) => decode(b.items[i] ?? rt.anyType, x));
  }
  if (json.kind === "array" && b instanceof rt.MapType) return map(b, json.items);
  if (json.kind === "object" && b instanceof rt.RecordType) return record(b.fields, json.entries, {});
  if (b instanceof rt.SumType) {
    if (json.kind === "string") {
      const variant = b.variants[b.rank(json.value)];
      if (variant === undefined || variant.fields.length > 0) unfit("not a variant");
      return { kind: json.value };
    }
    if (json.kind === "object" && json.entries.size === 1) {
      const [[kind, inner]] = [...json.entries] as [[string, Json]];
      const variant = b.variants[b.rank(kind)];
      if (variant === undefined || variant.fields.length === 0 || inner.kind !== "object") unfit("not a variant");
      return record(variant.fields, inner.entries, { kind });
    }
  }
  return unfit(`not a ${t.key}`);
}

function record(fs: readonly rt.Field[], entries: ReadonlyMap<string, Json>, out: Record<string, unknown>): unknown {
  if (entries.size !== fs.length) unfit("keys other than the fields");
  for (const f of fs) {
    const j = entries.get(f.name);
    if (j === undefined) unfit(`no ${f.name}`);
    out[f.prop] = decode(f.type, j);
  }
  return out;
}

function map(t: rt.MapType<unknown, unknown>, items: readonly Json[]): rt.OrdMap<unknown, unknown> {
  const records = keyedRecords(t);
  const first = records?.fields[0];
  let m = rt.OrdMap.empty<unknown, unknown>(t.keys);
  for (const item of items) {
    let k: unknown;
    let v: unknown;
    if (item.kind === "object" && records !== undefined && first !== undefined) {
      v = decode(records, item);
      k = (v as Record<string, unknown>)[first.prop];
    } else if (item.kind === "array" && item.items.length === 2) {
      const [kj, vj] = item.items as [Json, Json];
      k = decode(t.keys, kj);
      v = decode(t.values, vj);
    } else {
      unfit("not an entry");
    }
    if (m.has(k)) unfit("a key twice");
    m = m.set(k, v);
  }
  return m;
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
    const b = base(state.type);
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

export function document(members: readonly string[]): string {
  const text = `{${['"version":1', ...members].join(",")}}\n`;
  if (!isReadable(text)) throw new Full();
  return text;
}

/** What a document holds beside its version. */
export function entriesOf(json: Json): ReadonlyMap<string, Json> {
  if (json.kind !== "object") unfit("not an object");
  const held = new Map(json.entries);
  const version = held.get("version");
  if (version?.kind !== "number" || version.integer !== 1n) unfit("not version 1");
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
