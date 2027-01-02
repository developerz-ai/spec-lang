// The spec-lang runtime of the TypeScript printer: a program as data, and an app's manifest. This is the whole
// interface between generated code and a library's runtime (`src/lib/<name>/`): a library reads these, never
// the generated modules by name.

import { Blocked } from "./failure.ts";
import type { Came } from "./live.ts";
import { type Field, lazy, type Type } from "./types.ts";
import type { FailureValue, Handler, Machine, Note, ParamInfo, RuleInfo, Trace } from "./world.ts";

/** A state, with how to set it on a live world. */
export interface StateInfo<W> extends Field {
  /** The owned values of a type, or the registers of a device: a part of the world, and nothing that a check says or
   * draws from. */
  readonly ledger?: true;
  readonly set: (w: W, v: unknown) => void;
}

/** A `fn` as data. */
export interface FnInfo<W> {
  readonly id: string;
  readonly name: string;
  readonly why: string | undefined;
  readonly params: readonly ParamInfo<W>[];
  readonly result: Type;
  /** How somebody outside asks it. */
  readonly triggers?: readonly Note[];
  readonly call: (w: W, args: readonly unknown[]) => unknown;
}

/**
 * A `law` as data: which parameter is the trace, the rules it traces and those that may build its start. The compiler
 * says what its form decides: `wholeDecides` when a trace it holds of is one it holds of every prefix of;
 * `startsUnder`, the laws whose `false` keeps a trace of it from starting in a drawn world, itself among them when it
 * is assumed there; `bindsStored` when a stored world must meet it.
 */
export interface LawInfo<W> {
  readonly id: string;
  readonly params: readonly ParamInfo[];
  /** Which parameter is the trace; `undefined`: the law is over values. */
  readonly trace: number | undefined;
  /** Which is a second trace, where the law compares two runs. */
  readonly beside?: number;
  readonly traced: readonly RuleInfo<W>[];
  readonly start: readonly RuleInfo<W>[];
  readonly wholeDecides: boolean;
  readonly startsUnder: readonly string[];
  readonly bindsStored: boolean;
  /** Of a program in which something waits or falls due: the timers that fire in its trace, and what else happens. */
  readonly waits?: {
    readonly fires: readonly RuleInfo<W>[];
    readonly timed: boolean;
    /** Time passes only while nothing waits: it says by when something comes. */
    readonly prompt?: boolean;
    readonly crash: boolean;
    /** Of what it traces, what leads to a call to the outside: it is asked of traces with planned faults too. */
    readonly callsOut?: readonly RuleInfo<W>[];
  };
  /** It asks what comes after its trace, no later than `horizon` after the last step when that is there. */
  readonly ahead?: { readonly horizon?: bigint };
  /** What its rules are about, by the types of their parameters that key a state. */
  readonly things?: readonly Thing<W>[];
  readonly body: (w: W, args: readonly unknown[]) => boolean;
}

/** Things of one type: the states they key, and where a rule is given one, by the number of the parameter. */
export interface Thing<W> {
  readonly states: readonly string[];
  readonly params: readonly (readonly [RuleInfo<W>, number])[];
}

/** A `foreign` declaration: a call a library's runtime performs. */
export interface ExternInfo {
  /** The declaration, `module.name`. */
  readonly id: string;
  readonly lang: string;
  readonly library: string;
  readonly symbol: string;
  readonly params: readonly ParamInfo[];
  readonly result: Type;
}

/** A foreign declaration whose types are found when somebody first asks: other modules may still be loading. */
export function extern(
  names: Omit<ExternInfo, "params" | "result">,
  types: () => Pick<ExternInfo, "params" | "result">,
): ExternInfo {
  const found = lazy(types);
  return {
    ...names,
    get params() {
      return found().params;
    },
    get result() {
      return found().result;
    },
  };
}

/** The whole program as data: its world, rules, functions, laws and foreign calls. */
export interface Program<W extends Machine, V> {
  /** A world at its initial values, with these effect handlers. */
  readonly world: (handlers: Readonly<Record<string, Handler>>) => W;
  readonly states: readonly StateInfo<W>[];
  /** Every state's value now. */
  readonly value: (w: W) => V;
  readonly rules: readonly RuleInfo<W>[];
  readonly fns: readonly FnInfo<W>[];
  readonly laws: readonly LawInfo<W>[];
  readonly externs: readonly ExternInfo[];
  /** Every effect handler a world holds, by name. */
  readonly handlers: readonly string[];
}

/** A declaration an app parameter names. */
export type Named<W> =
  | { readonly kind: "rule"; readonly rule: RuleInfo<W> }
  | { readonly kind: "fn"; readonly fn: FnInfo<W> };

/** An `app`: its notes and parameters, as written; what its libraries' runtimes do with them is theirs. */
export interface App<W> {
  readonly name: string;
  /** The file that somebody starts: `book-shelf`. */
  readonly executable: string;
  /** What the names of its environment variables begin with: `BOOK_SHELF`. */
  readonly variables: string;
  readonly qualified: string;
  readonly target: string | undefined;
  /** The library whose app shape it has. */
  readonly shape: string | undefined;
  readonly notes: readonly Note[];
  /** `rules: [...]`, then the shape's parameters in the shape's order. */
  readonly params: readonly { readonly name: string; readonly decls: readonly Named<W>[] }[];
  /** Every rule the named declarations reach. */
  readonly rules: readonly RuleInfo<W>[];
  /** The states it stores between its runs, in declared order: each by its name in the program, and its key in a store. */
  readonly stored: readonly { readonly state: string; readonly key: string }[];
  readonly hidden?: Hidden;
  /**
   * Of a rule that somebody calls by words, by its id: what is said of a wrong one for a parameter, and of the right ones,
   * `Price, such as 2.50EUR`.
   */
  readonly wanted?: Readonly<Record<string, Readonly<Record<string, string>>>>;
  readonly sentences?: Sentences;
  /** For a library that answers whoever asks from outside. */
  readonly answers?: Answers;
}

/** What the program has for whoever is refused, by the name of the error: made of its data alone. */
export type Sentences = Readonly<Record<string, (data: readonly unknown[]) => string>>;

/** The sentence of a refusal; none where the program has nothing to say. */
export function sentenceOf<W>({ sentences }: App<W>, { name, data }: FailureValue): string | undefined {
  try {
    return sentences?.[name]?.(data) || undefined;
  } catch {
    // The call was refused for a reason of its own. That is told, whatever is wrong with the words for it.
    return undefined;
  }
}

/** What somebody outside can be told of an app. Each schema is a JSON Schema, written, of what a store writes. */
export interface Answers {
  /** The errors that a call can end with and that say more than their name, by that. */
  readonly errors: Readonly<Record<string, ErrorInfo>>;
  /** What the app names, by its id. */
  readonly calls: Readonly<Record<string, Asked>>;
  /** One object of those that others refer to, `#/components/schemas/Order`. */
  readonly schemas: string;
}

export interface ErrorInfo {
  /** The constant `status` of the kind that declares it. */
  readonly status?: number;
  /** What `fail` gives it, in order, and the schema of an object with that. */
  readonly data: readonly { readonly name: string; readonly type: Type }[];
  readonly schema: string;
  /** It has a sentence. */
  readonly says?: true;
}

/** A rule or a `fn` for whoever may call it. */
export interface Asked {
  /** The names of the errors that a call can end with. */
  readonly fails: readonly string[];
  /** The schemas of its parameters and of what it gives. */
  readonly params: readonly string[];
  readonly result: string;
}

/** What has a label, itself or in a part of it: a library writes it into the store and nowhere else. */
export interface Hidden {
  /** A state that it stores. */
  readonly world: boolean;
  /** Of a rule or a `fn`, by its id: the parameters, and `reply` for what it gives. */
  readonly calls: Readonly<Record<string, readonly string[]>>;
}

/** Whether a stored world meets the laws that bind one, each on a trace of no steps. */
export function lawful<W extends Machine, V>(program: Program<W, V>, w: W, still: (v: V) => Trace<V>): boolean {
  return program.laws.filter((l) => l.bindsStored).every((l) => l.body(w, [still(program.value(w))]));
}

type Implementation = (args: readonly unknown[], decl: ExternInfo) => unknown;

/** The foreign calls a library's runtime performs, by `library#symbol`. None are bound in the checks. */
const bound = new Map<string, Implementation>();

/** A library's runtime offers its foreign calls. */
export function provide(library: string, calls: Readonly<Record<string, Implementation>>): void {
  for (const [symbol, f] of Object.entries(calls)) bound.set(`${library}#${symbol}`, f);
}

/** A `foreign` body: the library's call when its runtime is here, else the check is blocked. */
export function foreign(decl: ExternInfo, args: readonly unknown[]): unknown {
  const f = bound.get(`${decl.library}#${decl.symbol}`);
  if (f === undefined) {
    const written = `foreign ${decl.lang} "${decl.library}#${decl.symbol}"`;
    throw new Blocked("B-FOREIGN", `reached ${decl.id}, which is ${written}: only a library's runtime runs it`);
  }
  return f(args, decl);
}

/** What a library's handler may read of the program: its foreign declarations and functions. */
export interface ProgramView {
  readonly externs: readonly ExternInfo[];
  readonly fns: readonly FnInfo<never>[];
}

/** Which call to the outside it is: the same whenever this step of this run is asked again. */
export interface Key {
  /** The task, the run's own key and the step: `parcels.bring/7/1.0.2`. */
  readonly run: string;
  /** The number of the store, drawn when it began: two stores may have a run of the same key. */
  readonly store: bigint;
}

/** A library's runtime, `src/lib/<name>/index.ts`: what it adds to an app. */
export interface Library {
  readonly name: string;
  /** The real effect handlers it implements, by handler name. */
  readonly handlers?: Readonly<Record<string, (program: ProgramView) => Handler>>;
  /** The calls to the outside it makes, by operation: given the key and the arguments, nothing for a call that was lost. */
  readonly calls?: Readonly<Record<string, (key: Key, args: readonly unknown[]) => Promise<Came>>>;
  /** The foreign calls it performs, by symbol. */
  readonly foreign?: Readonly<Record<string, Implementation>>;
  /** Runs the app, when this library gives the app its shape or its commands. */
  readonly main?: <W extends Machine, V>(app: App<W>, program: Program<W, V>, libraries: readonly Library[]) => void;
}

/** Every handler the program holds: a library's real one, or one that keeps nothing for a handler without operations. */
export function realHandlers(
  program: ProgramView & { readonly handlers: readonly string[] },
  libraries: readonly Library[],
): Record<string, Handler> {
  const out: Record<string, Handler> = {};
  for (const name of program.handlers) {
    const make = libraries.find((l) => l.handlers?.[name] !== undefined)?.handlers?.[name];
    out[name] = make?.(program) ?? { save: () => null, restore: () => {} };
  }
  return out;
}

/** Starts an app: binds its libraries' foreign calls, then hands it to the first library, which runs it. */
export function start<W extends Machine, V>(app: App<W>, program: Program<W, V>, libraries: readonly Library[]): void {
  for (const l of libraries) if (l.foreign !== undefined) provide(l.name, l.foreign);
  const run = libraries[0]?.main;
  if (run === undefined) throw new Error(`app ${app.name}: no library here runs it`);
  run(app, program, libraries);
}
