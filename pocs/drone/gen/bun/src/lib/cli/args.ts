// The `cli` library's runtime for TypeScript (libs/cli/real/ts): commands from the manifest. Each rule with
// trigger `cli("name")` is a command; its parameters become arguments by the derivation of the vocabulary card:
//   a parameter without a default: a positional argument `<name>`
//   `Bool` with a default: a switch `--name`
//   `Option[T]` or any other type with a default: `--name <value>`, at most once
//   `Set[T]` with a default: `--name <value>`, repeatable; repeats collapse
//   a sum without data: its variant names, as they are or in lower case
// A value is parsed by its base type, then checked against its declared type: outside it is a usage error.

import * as rt from "../../runtime/index.ts";
import { baseOf, wanted } from "./store/codec.ts";

/** How one argument becomes a value; `undefined` means that it is none. */
interface ArgType {
  /** What `--help` shows after a flag of this type. */
  readonly hint: string;
  readonly parse: (text: string) => unknown;
}

type Shape = "positional" | "switch" | "once" | "repeat";

export interface Param {
  readonly name: string;
  readonly shape: Shape;
  /** Absent for a switch. */
  readonly type: ArgType | undefined;
  /** For a repeated flag: the set's element type. */
  readonly set: rt.Type | undefined;
  /** For an option flag: a parsed value is `Some(value)`. */
  readonly some: boolean;
  /** This parameter's part of the command's `--help` line. */
  readonly usage: string;
  /** What a word that is none of the type is told: `Price, such as 2.50EUR`. */
  readonly wanted: string;
}

export interface Command<W> {
  readonly name: string;
  readonly rule: rt.RuleInfo<W>;
  readonly params: readonly Param[];
  /** A parameter has a label, so a word that is wrong is told by its place: it may be the value of that one. */
  readonly hides: boolean;
}

const DIGITS = /^-?[0-9]+$/;

/** The type's name: an alias's, a declared type's, or the base's. */
function typeName(t: rt.Type): string {
  if (t instanceof rt.AliasType || t instanceof rt.RecordType || t instanceof rt.SumType) return t.name;
  if (t instanceof rt.WhereType) return typeName(t.base);
  if (t instanceof rt.IntType) return "Int";
  if (t instanceof rt.TextType) return "Text";
  if (t instanceof rt.BoolType) return "Bool";
  return wanted(t);
}

/** The argument form of a declared type: parsed by its base, then checked whole. */
function argType(t: rt.Type): ArgType {
  const name = typeName(t);
  const b = baseOf(t);
  const checked = (v: unknown): unknown => (v !== undefined && t.conform(v) === undefined ? v : undefined);
  const hint = `<${name.toLowerCase()}>`;
  if (b instanceof rt.SumType && b.variants.every((v) => v.fields.length === 0)) {
    const names = b.variants.map((v) => v.name);
    const spelt = Map.groupBy(names, (n) => n.toLowerCase());
    // The word of a variant: its name in lower case, or the name itself where two are the same in lower case.
    const words = names.map((n) => (spelt.get(n.toLowerCase())?.length === 1 ? n.toLowerCase() : n));
    const parse = (text: string): unknown => {
      const kind = names.includes(text) ? text : names[words.indexOf(text)];
      return checked(kind === undefined ? undefined : b.make(kind));
    };
    const taken = words.filter((word) => {
      try {
        return parse(word) !== undefined;
      } catch {
        // A claim that stops says no.
        return false;
      }
    });
    return { hint: taken.join("|") || hint, parse };
  }
  if (b instanceof rt.WholeType && !rt.isWorded(b))
    return { hint, parse: (text) => checked(DIGITS.test(text) ? BigInt(text) : undefined) };
  if (b instanceof rt.BoolType) {
    return { hint, parse: (text) => checked(text === "true" ? true : text === "false" ? false : undefined) };
  }
  if (b instanceof rt.TextType) return { hint, parse: (text) => checked(text.isWellFormed() ? text : undefined) };
  if (rt.isWorded(b)) return { hint, parse: (text) => checked(b.read(text)) };
  return rt.stop("E-UNSUPPORTED", `a ${name} has no command-line form`);
}

function param(p: rt.ParamInfo, wanted: string): Param {
  const b = baseOf(p.type);
  if (!p.hasDefault) {
    return {
      name: p.name,
      shape: "positional",
      type: argType(p.type),
      set: undefined,
      some: false,
      usage: `<${p.name}>`,
      wanted,
    };
  }
  if (b instanceof rt.BoolType) {
    if (p.default?.() !== false) rt.stop("E-UNSUPPORTED", `--${p.name}: a switch starts false`);
    return {
      name: p.name,
      shape: "switch",
      type: undefined,
      set: undefined,
      some: false,
      usage: `[--${p.name}]`,
      wanted,
    };
  }
  if (b instanceof rt.SetType) {
    const type = argType(b.of);
    return {
      name: p.name,
      shape: "repeat",
      type,
      set: b.of,
      some: false,
      usage: `[--${p.name} ${type.hint}]...`,
      wanted,
    };
  }
  const some = b instanceof rt.OptionType;
  const type = argType(b instanceof rt.OptionType ? b.of : p.type);
  return { name: p.name, shape: "once", type, set: undefined, some, usage: `[--${p.name} ${type.hint}]`, wanted };
}

/** Every rule the app names with a `cli` trigger, in the app's order. */
export function commands<W>(app: rt.App<W>): readonly Command<W>[] {
  const out: Command<W>[] = [];
  const named = app.params.find((p) => p.name === "rules")?.decls ?? [];
  for (const d of named) {
    if (d.kind !== "rule") continue;
    const { rule } = d;
    for (const t of rule.triggers) {
      const arg = t.args[0]?.value;
      if (t.library === "cli" && t.name === "cli" && arg?.kind === "text") {
        const hides = rule.params.some((p) => app.hidden?.calls[rule.id]?.includes(p.name));
        const wanted = app.wanted?.[rule.id];
        const params = rule.params.map((p) => param(p, wanted?.[p.name] ?? ""));
        out.push({ name: arg.value, rule, params, hides });
      }
    }
  }
  return out;
}

/** What `--help` prints; `own` are the commands that no rule of the program is, each with its arguments. */
export function helpText<W>(bin: string, commands: readonly Command<W>[], own: readonly string[] = []): string {
  return [
    `usage: ${bin} <command> [args]`,
    "",
    "commands:",
    ...commands.map((c) => ["  ", c.name, ...c.params.map((p) => ` ${p.usage}`)].join("")),
    ...own.map((usage) => `  ${usage}`),
    "",
  ].join("\n");
}

export type Parsed<W> =
  | { readonly kind: "help"; readonly stream: "stdout" | "stderr" }
  | { readonly kind: "usage"; readonly message: string }
  | { readonly kind: "run"; readonly command: Command<W>; readonly values: readonly unknown[] };

const END_OF_FLAGS = "--";
const MISSING: unique symbol = Symbol("missing");

function usage(message: string): { readonly kind: "usage"; readonly message: string } {
  return { kind: "usage", message };
}

/** The parsing order of the cli vocabulary. The first problem from the left is the one reported. */
export function parse<W>(commands: readonly Command<W>[], argv: readonly string[]): Parsed<W> {
  if (argv.length === 0) return { kind: "help", stream: "stderr" };
  for (const a of argv) {
    if (a === END_OF_FLAGS) break;
    if (a === "--help" || a === "-h") return { kind: "help", stream: "stdout" };
  }
  const [name = "", ...rest] = argv;
  const command = commands.find((c) => c.name === name);
  if (command === undefined) {
    // Whoever leaves the command out says a value first.
    return usage(commands.some((c) => c.hides) ? "argument 1: unknown command" : `unknown command "${name}"`);
  }
  return parseArgs(command, rest);
}

function parseArgs<W>(command: Command<W>, args: readonly string[]): Parsed<W> {
  const { params } = command;
  // `undefined` lets the rule's own default apply.
  const values: unknown[] = params.map((p) => (p.shape === "positional" ? MISSING : undefined));
  const seen: boolean[] = params.map(() => false);
  const positionals = params.flatMap((p, i) => (p.shape === "positional" ? [i] : []));
  let filled = 0;
  let flagsEnded = false;

  for (let i = 0; i < args.length; i++) {
    const arg = args[i] as string;
    if (!flagsEnded && arg === END_OF_FLAGS) {
      flagsEnded = true;
      continue;
    }
    if (!flagsEnded && arg.startsWith("--")) {
      const at = params.findIndex((p) => p.shape !== "positional" && `--${p.name}` === arg);
      const p = params[at];
      if (p === undefined) return usage(command.hides ? `argument ${i + 2}: unknown flag` : `unknown flag ${arg}`);
      if (p.type === undefined) {
        if (seen[at]) return usage(`${arg} given twice`);
        values[at] = true;
      } else {
        // A value flag takes the next argument, whatever it is.
        const text = args[i + 1];
        if (text === undefined) return usage(`${arg} needs a value`);
        i++;
        if (p.shape === "once" && seen[at]) return usage(`${arg} given twice`);
        const value = p.type.parse(text);
        if (value === undefined) return usage(`${arg}: not a ${p.wanted}`);
        if (p.shape === "repeat" && p.set !== undefined) {
          const before = values[at] instanceof rt.OrdSet ? (values[at] as rt.OrdSet<unknown>) : rt.OrdSet.empty(p.set);
          values[at] = before.insert(value);
        } else {
          values[at] = p.some ? rt.some(value) : value;
        }
      }
      seen[at] = true;
      continue;
    }
    const at = positionals[filled];
    const p = at === undefined ? undefined : params[at];
    if (at === undefined || p?.type === undefined)
      return usage(command.hides ? `argument ${i + 2}: unexpected` : `unexpected argument "${arg}"`);
    const value = p.type.parse(arg);
    if (value === undefined) return usage(`<${p.name}>: not a ${p.wanted}`);
    values[at] = value;
    filled++;
  }

  const missing = params.find((p, i) => values[i] === MISSING && p.shape === "positional");
  if (missing !== undefined) return usage(`missing <${missing.name}>`);
  return { kind: "run", command, values };
}
