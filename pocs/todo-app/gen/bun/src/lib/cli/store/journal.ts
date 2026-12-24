// The `cli` library's runtime for TypeScript (libs/cli/real/ts): the journal of a run in the store, what each step gave, by
// its place. libs/cli/real/README.md says it for every language.

import * as rt from "../../../runtime/index.ts";
import { decode, encode, quote, unfit } from "./codec.ts";
import type { Json } from "./json-reader.ts";

/** `[1,0,2]`. */
export const stepType = rt.list(rt.int);

type Kept = rt.OrdMap<readonly bigint[], rt.Entry>;

/** A journal as a type of its own: a store has the list of its entries. */
export class JournalType extends rt.MapType<readonly bigint[], rt.Entry> {
  constructor(
    of: rt.MapType<readonly bigint[], rt.Entry>,
    private readonly journal: rt.Journal,
  ) {
    super(of.keys, of.values);
  }

  stored(v: Kept): string {
    return `[${[...v].map(([step, entry]) => `{"step":${encode(stepType, step)},${this.entry(entry)}}`).join(",")}]`;
  }

  /** `"site":"parcels.bring#2","ok":5`. */
  private entry(e: rt.Entry): string {
    if ("at" in e) return `"began":${encode(rt.time, e.at)}`;
    if (!("gave" in e)) throw new Error("the store has no form for a run that waits for another, and no app has one");
    const site = this.journal.sites[e.kind];
    if (site === undefined) throw new Error(`the store has no name for a step ${e.kind}`);
    const { gave } = e;
    const of = gave.kind === "Ok" ? `"ok":${encode(site.gives, gave.value)}` : `"fails":${this.failure(gave.error)}`;
    return `"site":${quote(site.name)},${of}`;
  }

  /** `"NoQuote"`, or its data by names or by places: `{"Lost":{"why":"strike"}}`, `{"Late":[3]}`. */
  private failure({ name, data }: rt.FailureValue): string {
    const error = this.journal.errors[name];
    if (error === undefined) return quote(name);
    const values = error.fields.map((f, i) => encode(f.type, data[i]));
    const of = error.named ? `{${values.map((v, i) => `${quote(error.fields[i]?.name ?? "")}:${v}`)}}` : `[${values}]`;
    return `{${quote(name)}:${of}}`;
  }

  taken(json: Json): Kept {
    if (json.kind !== "array") unfit("a journal is not a list");
    let all: Kept = rt.OrdMap.empty(this.keys);
    for (const item of json.items) {
      if (item.kind !== "object") unfit("an entry of a journal is not an object");
      const of = new Map(item.entries);
      const taken = (key: string): Json => {
        const value = of.get(key) ?? unfit(`an entry of a journal without ${key}`);
        of.delete(key);
        return value;
      };
      const step = decode(stepType, taken("step")) as readonly bigint[];
      const entry = this.entryOf(of, taken);
      if (of.size > 0) unfit("an entry of a journal with other keys");
      if (all.has(step)) unfit("a step twice");
      all = all.set(step, entry);
    }
    return all;
  }

  private entryOf(of: ReadonlyMap<string, Json>, taken: (key: string) => Json): rt.Entry {
    if (of.has("began")) return { kind: "Since", at: decode(rt.time, taken("began")) as bigint };
    const name = decode(rt.text, taken("site"));
    const [kind, site] =
      Object.entries(this.journal.sites).find(([, s]) => s.name === name) ?? unfit("an unknown step");
    if (of.has("fails")) return { kind, gave: { kind: "Err", error: this.error(taken("fails")) } };
    const value = decode(site.gives, taken("ok"));
    if (site.gives.conform(value) !== undefined) unfit("a step gave what is not of its type");
    return { kind, gave: { kind: "Ok", value } };
  }

  private error(json: Json): rt.FailureValue {
    const { errors } = this.journal;
    if (json.kind === "string") {
      if (Object.hasOwn(errors, json.value)) unfit("an error without its data");
      return failed(json.value, [], []);
    }
    const [only, ...more] = json.kind === "object" ? json.entries : [];
    if (only === undefined || more.length > 0) unfit("no error");
    const [name, held] = only;
    const error = Object.hasOwn(errors, name) ? errors[name] : undefined;
    if (error === undefined) unfit("an unknown error");
    const of = (i: number): Json | undefined => {
      if (error.named && held.kind === "object") return held.entries.get(error.fields[i]?.name ?? "");
      return !error.named && held.kind === "array" ? held.items[i] : undefined;
    };
    const size = held.kind === "object" ? held.entries.size : held.kind === "array" ? held.items.length : -1;
    if (size !== error.fields.length) unfit("an error with other data");
    const types = error.fields.map((f) => f.type);
    return failed(
      name,
      types.map((type, i) => decode(type, of(i) ?? unfit("an error with other data"))),
      types,
    );
  }
}

/** As the program fails with it, so that a pattern finds the types of the data. */
function failed(name: string, data: readonly unknown[], types: readonly rt.Type[]): rt.FailureValue {
  return rt.failureValue(new rt.Failure(name, data, types));
}

/** The runs of a task as a store has them; any other type is what it was. */
export function withJournal(type: rt.Type, journal: rt.Journal): rt.Type {
  if (!(type instanceof rt.MapType) || !(type.values instanceof rt.RecordType)) return type;
  const run: rt.RecordType<unknown> = type.values;
  const kept = run.fields.find((f) => f.name === "journal")?.type;
  if (!(kept instanceof rt.MapType)) return type;
  const own = new JournalType(kept, journal);
  const fields = run.fields.map((f) => (f.name === "journal" ? { ...f, type: own } : f));
  return new rt.MapType(type.keys, new rt.RecordType(run.key, () => fields, run.name));
}
