// The keys of `--json`, as the toolchain answers: a reply is taken apart into the path of each key and the kinds of its values,
// and replies of one form are put together. A program that reads replies goes by the form, so it is what a release promises.
import type { Named, Promises } from "./promises.ts";

export type Json = null | boolean | number | string | Json[] | { [key: string]: Json };
type Key = { times: number; kinds: Set<string> };
/** `objects`: by path, how many were seen there. A key that fewer of them have is not there each time. */
type Form = { objects: Map<string, number>; keys: Map<string, Key> };
export type Seen = Map<string, Form>;

/** Their keys are names out of the program, or what the program calls them. */
const BY_NAME = ["world", "with", "reads", "members", "noticed", "undecided"];

/** What stands in several answers in one form, by the key that holds it. */
const REQUEST = "a request to `edit`";
const PLACE = "a place in a file";
const SHARED: Record<string, string> = {
  "diagnostics[]": "a diagnostic",
  diagnostic: "a diagnostic",
  counterexample: "a counterexample",
  "test --find: run": "a counterexample",
  span: PLACE,
  at: PLACE,
  ...Object.fromEntries(["yes", "no", "mend", "instead", "edit", "test", "check"].map((key) => [key, REQUEST])),
};

/**
 * Not promised, by form: how hard something was looked for and by which way it was found. The next search or proof goes another,
 * and has other numbers. Nor is what the toolchain's own tests compare. "The reply" in src/README.md says so too. A path stands
 * for all below it.
 */
export const OPEN: Record<string, string[]> = {
  "a diagnostic": ["cost"],
  ask: ["alike", "hidden", "undecided", "unsaid"],
  "fill <hole>": ["alike", "looked"],
  laws: ["beside", "broke", "guesses", "held", "idle", "said"],
  test: ["checks[].digest"],
  prove: [
    ...["branches", "notSeen", "runs", "untried"].map((key) => `declarations[].${key}`),
    ...["certificate", "neverReached", "over", "reached", "run.own", "untested"].map((key) => `declarations[].claims[].${key}`),
    ...["bound", "branches", "by", "certificate", "held", "leans", "open", "untested"].map((key) => `laws[].${key}`),
  ],
};

/** What `src/README.md` calls the answer: a verb, with what makes it answer otherwise. */
export function formOf(verb: string, result: { [key: string]: Json }): string {
  const keys = Object.keys(result);
  if ((result.stage === "parse" || result.stage === "check") && verb !== "edit") return "a program with errors";
  if (keys.length === 1 && keys[0] === "why") return "a question without an answer";
  if (verb === "test" && "find" in result) return "test --find";
  if (verb === "test" && "replay" in result) return "test --replay";
  if (verb === "view") return "text" in result ? "view --as" : "decl" in result ? "view <decl>" : "view";
  if (verb === "fill") return "holes" in result ? "fill" : "fill <hole>";
  if (verb === "edit" && !("checks" in result)) return "edit, refused";
  if (keys.length === 1 && keys[0] === "written") return `${verb} --write`;
  return verb;
}

export const isObject = (value: Json | undefined): value is { [key: string]: Json } =>
  value !== undefined && value !== null && typeof value === "object" && !Array.isArray(value);

/** Takes one line of output apart. `verb`: the command, for what answers in a form of its own. */
export function see(seen: Seen, verb: string, reply: { [key: string]: Json }): void {
  const { result } = reply;
  if (typeof reply.event === "string") take(seen, `--stream: ${reply.event}`, "", reply);
  else if (!isObject(result)) take(seen, verb, "", reply);
  else {
    take(seen, "every answer", "", { ...reply, result: {} });
    take(seen, formOf(verb, result), "", result);
  }
}

const kindOf = (value: Json): string => {
  if (value === null) return "null";
  if (Array.isArray(value)) return "list";
  if (typeof value === "number") return Number.isInteger(value) ? "int" : "number";
  return { boolean: "bool", string: "text", object: "object" }[typeof value as "boolean" | "string" | "object"];
};

function take(seen: Seen, of: string, at: string, value: Json): void {
  const form = seen.get(of) ?? { objects: new Map(), keys: new Map() };
  seen.set(of, form);
  const note = (path: string, kind: string) => {
    const key = form.keys.get(path) ?? { times: 0, kinds: new Set() };
    form.keys.set(path, key);
    key.times++;
    key.kinds.add(kind);
  };
  const inside = (path: string, name: string, one: Json): void => {
    const shared = SHARED[`${of}: ${path}`] ?? SHARED[name];
    if (shared !== undefined && isObject(one)) {
      note(path, shared);
      take(seen, shared, "", one);
    } else {
      note(path, kindOf(one));
      if (Array.isArray(one)) for (const item of one) inside(`${path}[]`, `${name}[]`, item);
      else if (isObject(one)) take(seen, of, path, one);
    }
  };
  if (!isObject(value)) throw new Error(`${of}: ${at} is no object`);
  const byName = BY_NAME.includes(at.slice(at.lastIndexOf(".") + 1));
  form.objects.set(at, (form.objects.get(at) ?? 0) + (byName ? 0 : 1));
  for (const [name, one] of Object.entries(value)) {
    const key = byName ? "*" : name;
    inside(at === "" ? key : `${at}.${key}`, key, one);
  }
}

/** Every key that was shown, promised or not. */
export const shown = (seen: Seen): Set<string> => new Set([...seen.values()].flatMap(({ keys }) => [...keys.keys()].flatMap(keysOf)));

export const keysOf = (path: string): string[] => path.replaceAll(/\[\]|\?/g, "").split(".");

/** By form, each path with its kinds; a `?` behind one that is not there each time. */
export function forms(seen: Seen): Promises["replies"] {
  const sorted = [...seen].sort(([a], [b]) => (a < b ? -1 : 1));
  return Object.fromEntries(sorted.map(([of, form]) => [of, formed(form, OPEN[of] ?? [])]));
}

function formed({ objects, keys }: Form, open: string[]): Named {
  const isOpen = (path: string) => open.some((key) => path === key || path.startsWith(`${key}.`) || path.startsWith(`${key}[`));
  const promised = [...keys].filter(([path]) => !isOpen(path));
  const lines = promised.map(([path, { times, kinds }]) => {
    const at = path.slice(0, Math.max(0, path.lastIndexOf(".")));
    const some = !/(\[\]|\*)$/.test(path) && times < (objects.get(at) ?? 0);
    // A number that has come out whole is still a number.
    const all = [...kinds].filter((kind) => kind !== "int" || !kinds.has("number"));
    return [some ? `${path}?` : path, all.sort().join("|")] as const;
  });
  return Object.fromEntries(lines.sort(([a], [b]) => (a < b ? -1 : 1)));
}
