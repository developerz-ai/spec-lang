// The `http` library's runtime for TypeScript (libs/http/real/ts): what a request says, before anything runs. Bun has read
// it as HTTP and holds it to the limits; here it becomes the arguments of a call, or the answer that it is wrong.

import * as rt from "../../runtime/index.ts";
import { baseOf, decode, quote, Unfit, wanted } from "../cli/store/codec.ts";
import { type Json, readJson } from "../cli/store/json-reader.ts";
import { type Answer, wrong } from "./answer.ts";
import { type Caller, decoded, type Param, type Route } from "./routes.ts";

/** A request cannot become a call. */
export class Refused extends Error {
  constructor(readonly answer: Answer) {
    super(answer.error);
  }
}

function bad(why: string, parameter?: string): never {
  const named = parameter === undefined ? {} : { parameter: quote(parameter) };
  throw new Refused(wrong(400, "BadRequest", { ...named, why: quote(why) }));
}

/** The value of a parameter as it was sent; `undefined` where it was not. */
export type Given = (param: Param) => Json | undefined;

/** The path of a request, and what stands behind its `?`. */
export function targetOf(url: string): { readonly path: string; readonly query: string } {
  // Whatever the `Host` says is no part of either.
  const target = url.replace(/^https?:\/\/[^/?#]*/, "").replace(/#.*$/s, "");
  const at = target.indexOf("?");
  return at < 0 ? { path: target, query: "" } : { path: target.slice(0, at), query: target.slice(at + 1) };
}

/**
 * The arguments of the call but for the caller, by their places; one that takes its default is `undefined`. `names` are
 * all that the request has in each place.
 */
export function argumentsOf<W>(
  route: Route<W>,
  given: Given,
  names: Readonly<Record<"query" | "body", readonly string[]>>,
): readonly unknown[] {
  for (const place of ["query", "body"] as const) {
    const extra = names[place].find((name) => !route.params.some((p) => p.info.name === name && p.from === place));
    if (extra !== undefined) bad("no parameter of this request", extra);
  }
  const values: unknown[] = [];
  for (const param of route.params) values[param.at] = argument(param, given(param));
  return values;
}

function argument({ info }: Param, json: Json | undefined): unknown {
  if (json === undefined) {
    if (info.hasDefault) return undefined;
    if (baseOf(info.type) instanceof rt.OptionType) return rt.none;
    bad(`missing: ${wanted(info.type)}`, info.name);
  }
  try {
    return decode(info.type, json, { at: info.name, isAsked: true });
  } catch (e) {
    if (e instanceof Unfit) bad(e.message, e.at);
    throw e;
  }
}

// ---- words: a path and a query string ----

/** What a word says for the type: a word for a number is one of JSON, any other is a string. */
function wordOf(type: rt.Type, word: string): Json {
  const base = baseOf(type);
  if (base instanceof rt.OptionType) return wordOf(base.of, word);
  if (base instanceof rt.BoolType && (word === "true" || word === "false"))
    return { kind: "bool", value: word === "true" };
  if (base instanceof rt.WholeType && !rt.isWorded(base) && /^(0|-?[1-9][0-9]*)$/.test(word))
    return { kind: "number", integer: BigInt(word) };
  return { kind: "string", value: word };
}

/** `?tag=a&tag=b`, by name; a `+` is a space, as a form sends it. */
export function queryOf(query: string): ReadonlyMap<string, readonly string[]> {
  const all = new Map<string, string[]>();
  for (const pair of query.split("&")) {
    if (pair === "") continue;
    const at = pair.indexOf("=");
    const [name, value] = [at < 0 ? pair : pair.slice(0, at), at < 0 ? "" : pair.slice(at + 1)].map((t) =>
      decoded(t.replaceAll("+", " ")),
    );
    if (name === undefined || value === undefined) bad("the query string is not UTF-8, percent-encoded");
    const values = all.get(name);
    if (values === undefined) all.set(name, [value]);
    else values.push(value);
  }
  return all;
}

export function givenByWords(path: ReadonlyMap<string, string>, query: ReadonlyMap<string, readonly string[]>): Given {
  return ({ info, from }) => {
    if (from === "path") return wordOf(info.type, path.get(info.name) ?? "");
    const words = query.get(info.name);
    const base = baseOf(info.type);
    if (base instanceof rt.ListType || base instanceof rt.SetType) {
      if (words === undefined && info.hasDefault) return undefined;
      return { kind: "array", items: (words ?? []).map((w) => wordOf(base.of, w)) };
    }
    if (words !== undefined && words.length > 1) bad("given twice", info.name);
    return words === undefined ? undefined : wordOf(info.type, words[0] ?? "");
  };
}

// ---- the body ----

/** Strict UTF-8; a byte-order mark is kept, so the reader of JSON refuses it. */
const utf8 = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true });

const NO_JSON = {
  syntax: "the body is not JSON",
  duplicate: "an object of the body has a key twice",
  deep: "the body has more than 64 arrays and objects one in another",
} as const;

/** The members of a body; one that is not there has none. */
export function bodyOf(bytes: Uint8Array): ReadonlyMap<string, Json> {
  if (bytes.length === 0) return new Map();
  let text: string;
  try {
    text = utf8.decode(bytes);
  } catch (e) {
    if (e instanceof TypeError) bad("the body is not UTF-8");
    throw e;
  }
  const read = readJson(text);
  if (!read.ok) bad(NO_JSON[read.problem]);
  if (read.value.kind !== "object") bad("the body is not a JSON object");
  return read.value.entries;
}

export function isJson(type: string | null): boolean {
  return type !== null && /^application\/json[ \t]*(;[ \t]*charset[ \t]*=[ \t]*(utf-8|"utf-8")[ \t]*)?$/i.test(type);
}

// ---- who asks ----

/** The first caller whose key the request has, and that key. */
export function keyOf<W>(
  callers: readonly Caller<W>[],
  headers: Headers,
): { readonly caller: Caller<W>; readonly key: string } | undefined {
  for (const caller of callers) {
    const key = keyIn(caller, headers);
    if (key !== undefined) return { caller, key };
  }
  return undefined;
}

function keyIn<W>({ keyIn }: Caller<W>, headers: Headers): string | undefined {
  switch (keyIn.kind) {
    case "bearer":
      return /^bearer +([A-Za-z0-9._~+/=-]+)$/i.exec(headers.get("authorization") ?? "")?.[1];
    case "cookie": {
      const pairs = (headers.get("cookie") ?? "").split(";").map((pair) => pair.trim());
      const values = pairs.flatMap((p) => (p.startsWith(`${keyIn.name}=`) ? [p.slice(keyIn.name.length + 1)] : []));
      // One that stands twice was put there by somebody else.
      return values.length === 1 && /^[!#-+\--:<-[\]-~]+$/.test(values[0] ?? "") ? values[0] : undefined;
    }
    case "header": {
      const value = headers.get(keyIn.name);
      return value !== null && /^[ -~]+$/.test(value) ? value : undefined;
    }
  }
}

/** A browser says of which site the page is that sends it. */
export function isOfAnotherSite(headers: Headers): boolean {
  const origin = headers.get("origin");
  return origin !== null && origin.replace(/^https?:\/\//, "") !== headers.get("host");
}
