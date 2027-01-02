// What a release promises for its major version (docs/STABILITY.md), as lists: the codes of the diagnostics, the reserved words,
// the names of the core library and of `cli`, the notes, the options, the tools a model is served, and the keys of `--json`.
// promised.json holds what the last release had. Nobody writes it by hand: bump.ts does, and `promised.ts --write` before 1.0.
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { ROOT, treeFiles } from "../lib/files.ts";

/** By name, what somebody who uses it relies on: a signature, the kind of a value. */
export type Named = Record<string, string>;
/** What stands behind an option or in an argument: a type, `nothing`, or one of these words. */
export type Takes = string | string[];
export type Tool = { arguments: Record<string, Takes>; required: string[] };
export type Promises = {
  version: string;
  codes: string[];
  /** These are no names. The one list that may lose a word and never gain one. */
  reserved: string[];
  names: Named;
  /** Those of the language: a library declares no kind of such a name. */
  kinds: string[];
  /** By note, the kinds of declaration that it means something on. */
  notes: Record<string, string[]>;
  /** By command, each option with what stands behind it. */
  options: Record<string, Record<string, Takes>>;
  tools: Record<string, Tool>;
  /** By answer, each key and the kinds of its value. A `?` ends the path of a key that is not there each time. */
  replies: Record<string, Named>;
};

export const PROMISED = join(import.meta.dir, "promised.json");

const read = (file: string): string => readFileSync(join(ROOT, file), "utf8");
export const sorted = <T>(of: Iterable<readonly [string, T]>): Record<string, T> =>
  Object.fromEntries([...of].sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0)));

/** What the last release had; none before there is a file. */
export const promised = (): Promises | undefined =>
  existsSync(PROMISED) ? (JSON.parse(readFileSync(PROMISED, "utf8")) as Promises) : undefined;

/** The part that stands in the sources. */
export function written(): Pick<Promises, "codes" | "reserved" | "names" | "kinds" | "notes" | "tools"> {
  const codes = read("src/crates/diag/codes.md").matchAll(/^\| `([EFW](?:-[A-Z]+)+)` \|/gm);
  const [, words = ""] = /RESERVED: \[&str; \d+\] = \[([^\]]*)\]/.exec(read("src/crates/syntax/src/token.rs")) ?? [];
  const [, kinds = ""] = /CORE_KINDS: \[&str; \d+\] =\s*\[([^\]]*)\]/.exec(read("src/crates/ir/src/expand/mod.rs")) ?? [];
  const [, free = ""] = /FREE_NAMES: &\[&str\] = &\[([^\]]*)\]/.exec(read("src/crates/ir/src/lower/expr/free.rs")) ?? [];
  return {
    codes: [...codes].map(([, code = ""]) => code).sort(),
    reserved: quoted(words).sort(),
    names: sorted([
      ...quoted(free).map((name) => [name, "a name of core"] as const),
      ...["members", "vocab"].flatMap((file) => signatures(read(`libs/core/${file}.slg`))),
      ...signatures(read("libs/cli/vocab.slg")).map(([name, is]) => [`cli: ${name}`, is] as const),
    ]),
    kinds: quoted(kinds).sort(),
    notes: notes(),
    tools: tools(read("src/crates/mcp/src/tools.json")),
  };
}

const quoted = (text: string): string[] => [...text.matchAll(/"([^"]+)"/g)].map(([, word = ""]) => word);

/**
 * The declarations of a vocabulary or of core's table of members, by name, each with its signature on one line. The notes that
 * a caller sees are part of it; the body behind it, its reason and its examples are not. The sources are in their one layout.
 */
export function signatures(source: string): [string, string][] {
  const out: [string, string][] = [];
  const around: string[] = [];
  let seen: string[] = [];
  let hidden = false;
  let skips = false;
  for (const line of source.split("\n")) {
    const text = line.trim();
    // What spans lines is a table of cases or a body: neither is seen by a caller, and both end where they began.
    if (skips) skips = !/^[)}]/.test(line);
    else if (text === "" || text.startsWith("//") || text.startsWith("@why(")) continue;
    else if (text === "@cases(") skips = true;
    else if (text.startsWith("@")) {
      if (!text.startsWith("@cases(")) seen.push(text);
    } else if (text === "}") around.pop();
    else {
      const [, kind = "", name = ""] = /^(?:pub )?(type|fn|rule|note|test|handler) (\w+)/.exec(text) ?? [];
      if (name === "") throw new Error(`no declaration: ${line}`);
      // Core's own helpers: a `fn` that is not `pub` and stands in no type or handler.
      hidden = kind === "fn" && around.length === 0 && !text.startsWith("pub ");
      const opens = text.endsWith("{");
      const own = kind === "type" || kind === "handler" ? text.replace(/ \{$/, "") : text.slice(0, bodyOf(text));
      const is = [...seen, own.replace(/^pub /, "").replace(/;$/, "")].join(" ");
      if (!hidden) out.push([[...around, kind === "note" ? `@${name}` : name].join("."), is]);
      seen = [];
      if (opens && (kind === "type" || kind === "handler")) around.push(name);
      else if (opens) skips = true;
    }
  }
  return out;
}

/** Where the body of a declaration begins: at the `=` that stands in no parentheses. The others are of defaults. */
function bodyOf(text: string): number | undefined {
  let depth = 0;
  for (const [i, c] of [...text].entries()) {
    if (c === "(") depth++;
    else if (c === ")") depth--;
    else if (depth === 0 && text.startsWith(" = ", i)) return i;
  }
  return undefined;
}

/** The core notes, from their tables in the toolchain. */
function notes(): Record<string, string[]> {
  const dir = "src/crates/ir/src/lower/note/";
  const source = treeFiles()
    .filter((f) => f.startsWith(dir) && f.endsWith(".rs"))
    .map(read)
    .join("\n");
  const [, places = ""] = /const PLACES: &\[&str\] = &\[([^\]]*)\]/.exec(source) ?? [];
  const rows = [...source.matchAll(/NoteSpec \{\s*name: "(\w+)",[^;]*?means_on: (?:&\[([^\]]*)\]|PLACES)/g)];
  const all = rows.map(([, name = "", on]) => [`@${name}`, quoted(on ?? places).sort()] as const);
  if (all.length !== source.match(/NoteSpec \{\s*name: "/g)?.length) throw new Error(`${dir}: a note in a form that is not read`);
  return sorted(all.filter(([, on]) => on.length > 0));
}

type Schema = { type?: string; enum?: string[]; items?: Schema; properties?: Record<string, Schema>; required?: string[] };

/** The tools of `spec-lang mcp`, each argument with its type; those of an object in a list as `edits[].op`. */
export function tools(json: string): Record<string, Tool> {
  const flat = (at: string, s: Schema): { all: [string, Takes][]; required: string[] } => {
    const inside = Object.entries(s.properties ?? {}).map(([name, p]) => {
      const path = `${at}${name}`;
      const below = p.items?.properties === undefined ? { all: [], required: [] } : flat(`${path}[].`, p.items);
      const is = p.enum ?? (p.items?.type === undefined ? (p.type ?? "any") : `${p.type} of ${p.items.type}`);
      return { all: [[path, is] as [string, Takes], ...below.all], required: below.required };
    });
    const required = [...(s.required ?? []).map((name) => `${at}${name}`), ...inside.flatMap((i) => i.required)];
    return { all: inside.flatMap((i) => i.all), required };
  };
  const all = JSON.parse(json) as { name: string; inputSchema: Schema }[];
  return sorted(
    all.map(({ name, inputSchema }) => {
      const { all: args, required } = flat("", inputSchema);
      return [name, { arguments: sorted(args), required: required.sort() }] as const;
    }),
  );
}

/** The commands for work on the toolchain itself, as `spec-lang --help` names them: they may go. */
export function ownCommands(help: string): string[] {
  const [, names] = /For work on the toolchain\s+itself: ([\w, ]+)\./.exec(help) ?? [];
  if (names === undefined) throw new Error("`spec-lang --help` does not say which commands are for work on the toolchain itself");
  return names.split(", ");
}

/** The flags for the toolchain's own tests, as the help of a command lists them: no shell completes them, and they may go. */
export function ownFlags(help: string): string[] {
  const [, below = ""] = /^For the toolchain's own tests: .*\n((?: {2}.*\n)*)/m.exec(help) ?? [];
  return [...below.matchAll(/^ {2}(--[\w-]+)/gm)].map(([, flag = ""]) => flag);
}

/** The options of each command but `own` as `completions fish` has them. */
export function options(fish: string, own: string[]): Promises["options"] {
  const of: Promises["options"] = {};
  for (const line of fish.split("\n")) {
    const command = / '__fish_use_subcommand' -f -a (\S+)/.exec(line)?.[1];
    if (command !== undefined && !own.includes(command)) of[command] = {};
    const [, by = "", flag = "", takes, words] =
      /-n '__fish_seen_subcommand_from (\S+)' -l (\S+)(?: -([rx]))?(?: -a '([^']*)')?$/.exec(line) ?? [];
    const its = of[by];
    if (its !== undefined) its[`--${flag}`] = words?.split(" ") ?? (takes === undefined ? "nothing" : "a value");
  }
  return sorted(Object.entries(of).map(([command, own]) => [command, sorted(Object.entries(own))] as const));
}

const lacks = (of: readonly string[], all: readonly string[]): string[] => all.filter((one) => !of.includes(one));
const kinds = (text: string): string[] => text.split("|");
const said = (takes: Takes): string => (typeof takes === "string" ? takes : takes.join(" | "));

/** Whether all that could stand there still can. */
function takesAll(was: Takes, is: Takes): boolean {
  if (typeof was === "string") return was === is;
  return typeof is === "string" ? is === "a value" || is === "string" : lacks(is, was).length === 0;
}

/** What would break somebody who goes by `then`, a line each. */
export function broken(then: Promises, now: Promises): string[] {
  const both = <T>(was: Record<string, T>, is: Record<string, T>, what: string, compare: (was: T, is: T, name: string) => string[]) =>
    Object.entries(was).flatMap(([name, one]) => {
      const other = is[name];
      return other === undefined ? [`${what} ${name} is gone`] : compare(one, other, name);
    });
  return [
    ...lacks(now.codes, then.codes).map((code) => `the code ${code} is gone`),
    ...lacks(then.reserved, now.reserved).map((word) => `${word} is a reserved word now, and may have been a name`),
    ...both(then.names, now.names, "the name", (was, is, name) => (was === is ? [] : [`${name} was \`${was}\` and is \`${is}\``])),
    ...lacks(now.kinds, then.kinds).map((kind) => `the kind ${kind} is gone`),
    ...both(then.notes, now.notes, "the note", (was, is, name) =>
      lacks(is, was).map((kind) => `${name} means nothing on a ${kind} any more`),
    ),
    ...both(then.options, now.options, "the command", (was, is, command) =>
      both(was, is, `${command}: the option`, (took, takes, flag) =>
        takesAll(took, takes) ? [] : [`${command}: ${flag} took ${said(took)} and takes ${said(takes)}`],
      ),
    ),
    ...both(then.tools, now.tools, "the tool", (was, is, tool) => [
      ...both(was.arguments, is.arguments, `the tool ${tool}: the argument`, (took, takes, name) =>
        takesAll(took, takes) ? [] : [`the tool ${tool}: ${name} was ${said(took)} and is ${said(takes)}`],
      ),
      ...lacks(was.required, is.required).map((name) => `the tool ${tool} asks for ${name} now`),
    ]),
    ...both(then.replies, now.replies, "the answer", answer),
  ];
}

/** A number may come out whole, as seconds do by chance. */
const withWhole = (all: string[]): string[] => (all.includes("number") ? [...all, "int"] : all);

/** `now` as it is to be written down: what was promised as a number stays one, also when it has come out whole this time. */
export function withNumbers(then: Promises | undefined, now: Promises): Promises {
  const replies = Object.entries(now.replies).map(([of, keys]) => {
    const was = then?.replies[of] ?? {};
    const number = (path: string) => kinds(was[path] ?? was[path.replace(/\?$/, "")] ?? was[`${path}?`] ?? "").includes("number");
    const all = Object.entries(keys).map(([path, kind]) => {
      const whole = kinds(kind).map((one) => (one === "int" && number(path) ? "number" : one));
      return [path, whole.sort().join("|")] as const;
    });
    return [of, Object.fromEntries(all)] as const;
  });
  return { ...now, replies: Object.fromEntries(replies) };
}

/** What changed in the keys of one answer. One that is there each time may not begin to be left out; the other way is fine. */
function answer(was: Named, is: Named, of: string): string[] {
  return Object.entries(was).flatMap(([path, kind]) => {
    const key = path.replace(/\?$/, "");
    const now = is[key] ?? is[`${key}?`];
    if (now === undefined) return [`${of}: the key ${key} is gone`];
    const more = lacks(withWhole(kinds(kind)), kinds(now));
    return [
      ...(more.length === 0 ? [] : [`${of}: ${key} was ${kind} and is ${now}`]),
      ...(path === key && is[key] === undefined ? [`${of}: the key ${key} was there each time and is not now`] : []),
    ];
  });
}

/** What `now` has and `then` had not, a line each: for the changelog. */
export function added(then: Promises, now: Promises): string[] {
  const of = (p: Promises): string[] => [
    ...p.codes.map((code) => `the code ${code}`),
    ...Object.keys(p.names).map((name) => `the name ${name}`),
    ...p.kinds.map((kind) => `the kind ${kind}`),
    ...Object.entries(p.notes).flatMap(([note, on]) => on.map((kind) => `the note ${note} on a ${kind}`)),
    ...Object.entries(p.options).flatMap(([command, all]) => [
      `the command ${command}`,
      ...Object.keys(all).map((flag) => `${command} ${flag}`),
    ]),
    ...Object.entries(p.tools).flatMap(([tool, { arguments: all }]) => [
      `the tool ${tool}`,
      ...Object.keys(all).map((name) => `the tool ${tool}: ${name}`),
    ]),
    ...Object.entries(p.replies).flatMap(([one, all]) => Object.keys(all).map((path) => `${one}: the key ${path.replace(/\?$/, "")}`)),
  ];
  return lacks(of(then), of(now));
}
