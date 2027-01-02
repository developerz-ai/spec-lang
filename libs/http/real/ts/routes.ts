// The `http` library's runtime for TypeScript (libs/http/real/ts): the paths of an app, from its manifest. That a path has
// one rule, that its names are parameters and that a word can say each of them, `spec-lang build` has seen to.

import type * as rt from "../../runtime/index.ts";

export const METHODS = ["GET", "POST", "PUT", "PATCH", "DELETE"] as const;
export type Method = (typeof METHODS)[number];

/** Where a request has the value of a parameter. */
export type Place = "path" | "query" | "body";

export interface Param {
  readonly info: rt.ParamInfo;
  /** Its place among the parameters of the call. */
  readonly at: number;
  readonly from: Place;
}

/** What answers one method of one path. */
export interface Route<W> {
  readonly method: Method;
  /** As the program has it, `/orders/{id}`. */
  readonly path: string;
  /** Its parts between the slashes; a name in braces is a parameter. */
  readonly parts: readonly string[];
  readonly asks: Asks<W>;
  /** All but the caller. */
  readonly params: readonly Param[];
  /** The parameter `by`, the first. */
  readonly by: rt.ParamInfo | undefined;
  /** It has a label, so no line of the log says who asks. */
  readonly hidesCaller: boolean;
}

/** The rule that does it, or the `fn` that answers. */
export type Asks<W> =
  | { readonly kind: "rule"; readonly rule: rt.RuleInfo<W> }
  | { readonly kind: "fn"; readonly fn: rt.FnInfo<W> };

export function calledOf<W>(asks: Asks<W>): rt.RuleInfo<W> | rt.FnInfo<W> {
  return asks.kind === "rule" ? asks.rule : asks.fn;
}

/** Which header a caller's key is in. */
export type KeyIn =
  | { readonly kind: "bearer" }
  | { readonly kind: "cookie"; readonly name: string }
  | { readonly kind: "header"; readonly name: string };

/** A `fn` that says whose a key is. */
export interface Caller<W> {
  readonly keyIn: KeyIn;
  readonly fn: rt.FnInfo<W>;
}

export interface Routes<W> {
  readonly all: readonly Route<W>[];
  readonly callers: readonly Caller<W>[];
}

export function routesOf<W>(app: rt.App<W>): Routes<W> {
  const named = (param: string) => app.params.find((p) => p.name === param)?.decls ?? [];
  const all = [...named("rules"), ...named("queries")].flatMap((d) => routes(app, d));
  const callers = named("callers").flatMap((d) => (d.kind === "fn" ? keysOf(d.fn) : []));
  return { all, callers };
}

const ownTriggers = (notes: readonly rt.Note[]) => notes.filter((n) => n.library === "http");

function textOf(note: rt.Note): string {
  const value = note.args[0]?.value;
  return value?.kind === "text" ? value.value : "";
}

function routes<W>(app: rt.App<W>, asks: Asks<W>): readonly Route<W>[] {
  const { id, params, triggers } = calledOf(asks);
  const hidesCaller = app.hidden?.calls[id]?.includes("by") === true;
  return ownTriggers(triggers ?? []).flatMap((note) => {
    const method = METHODS.find((m) => note.name === `http.${m.toLowerCase()}`);
    if (method === undefined) return [];
    const path = textOf(note);
    const parts = path.split("/").slice(1);
    const other = method === "GET" || method === "DELETE" ? "query" : "body";
    const of = params.map((info, at): Param => ({ info, at, from: parts.includes(`{${info.name}}`) ? "path" : other }));
    const by = of.find((p) => p.info.name === "by")?.info;
    return [{ method, path, parts, asks, params: of.filter((p) => p.info !== by), by, hidesCaller }];
  });
}

function keysOf<W>(fn: rt.FnInfo<W>): readonly Caller<W>[] {
  return ownTriggers(fn.triggers ?? []).flatMap((note): readonly Caller<W>[] => {
    if (note.name === "http.bearer") return [{ keyIn: { kind: "bearer" }, fn }];
    const kind = (["cookie", "header"] as const).find((k) => note.name === `http.${k}`);
    return kind === undefined ? [] : [{ keyIn: { kind, name: textOf(note) }, fn }];
  });
}

const isName = (part: string) => part.startsWith("{");

/** At the first part in which two paths differ, the one with a word goes before the one with a name. */
function byParts<W>(a: Route<W>, b: Route<W>): number {
  for (let i = 0; i < Math.min(a.parts.length, b.parts.length); i++) {
    const [x = "", y = ""] = [a.parts[i], b.parts[i]];
    if (isName(x) !== isName(y)) return isName(x) ? 1 : -1;
  }
  return 0;
}

export interface Found<W> {
  readonly route: Route<W>;
  /** What stands where the path has a name, decoded. */
  readonly words: ReadonlyMap<string, string>;
}

/** What answers the path by some method, the one that is meant first; `undefined` for a path that is no text. */
export function find<W>(routes: Routes<W>, path: string): readonly Found<W>[] | undefined {
  const parts: string[] = [];
  for (const part of path.split("/").slice(1)) {
    const text = decoded(part);
    if (text === undefined) return undefined;
    parts.push(text);
  }
  const found = routes.all.flatMap((route) => {
    if (route.parts.length !== parts.length) return [];
    const words = new Map<string, string>();
    for (const [i, part] of route.parts.entries()) {
      const given = parts[i] ?? "";
      if (isName(part) && given !== "") words.set(part.slice(1, -1), given);
      else if (part !== given) return [];
    }
    return [{ route, words }];
  });
  return found.sort((a, b) => byParts(a.route, b.route));
}

/** Percent-encoded UTF-8 as text; `undefined` when it is none. */
export function decoded(text: string): string | undefined {
  try {
    return decodeURIComponent(text);
  } catch (e) {
    if (e instanceof URIError) return undefined;
    throw e;
  }
}
