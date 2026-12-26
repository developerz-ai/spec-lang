// `runs.txt`: what the app of a program does at a shell, byte for byte (README.md: what an app does). Every target's
// app is held against the same bytes, so what one of them stored each of the others reads.
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, dirname, join } from "node:path";
import { openToOthers } from "./files.ts";
import { Pool } from "./pool.ts";
import type { Ran } from "./process.ts";

/** One call of the executable, and what a user sees of it. */
export type Call = {
  kind: "call";
  args: string[];
  out: string;
  err: string;
  log: string;
  code: number;
  stops?: string;
  /** It is killed as soon as this file of its directory has a line that begins so. */
  dies?: { file: string; line: string };
};
/** `seed` writes the store, `store` says what it holds; `null` is no file. */
export type Step =
  | Call
  | { kind: "seed"; text: string }
  | { kind: "store"; text: string | null }
  /** For every call after it in the case. */
  | { kind: "env"; name: string; value: string }
  /** For every call after it, the time instead of the system's: milliseconds since 1970. */
  | { kind: "clock"; ms: string };
export type Case = { name: string; steps: Step[] };
export type Runs = {
  bin: string;
  store: string;
  /** By target, the app that is printed for it. */
  apps: Map<string, string>;
  /** By target, the code its app is refused with, while its checks are not. */
  refused: Map<string, string>;
  cases: Case[];
};

/** What a shell says of a command that was killed. */
const KILLED = 137;

/** The text of a line: as it stands, or a JSON string literal after `j`. */
function textOf(sigil: string, rest: string): string {
  const text: unknown = sigil.endsWith("j") ? JSON.parse(rest) : rest;
  if (typeof text !== "string") throw new Error("not a JSON string");
  return text;
}

function argsOf(rest: string): string[] {
  const args: unknown = JSON.parse(rest);
  if (!Array.isArray(args) || !args.every((a) => typeof a === "string")) throw new Error("not a JSON array of strings");
  return args;
}

export function parseRuns(text: string, targets: string[]): Runs {
  const runs: Runs = { bin: "", store: "", apps: new Map(), refused: new Map(), cases: [] };
  let call: Call | undefined;
  const head = (line: string): void => {
    const [word, name = "", app = "", code, ...rest] = line.split(" ");
    if ((word === "bin" || word === "store") && name !== "" && app === "" && runs[word] === "") runs[word] = name;
    else if (word === "app" && targets.includes(name) && app !== "" && rest.length === 0 && !runs.apps.has(name)) {
      runs.apps.set(name, app);
      if (code !== undefined) runs.refused.set(name, code);
    } else throw new Error("not `bin <name>`, `store <path>` or `app <target> <App> [<code>]`, each once");
  };
  const step = (steps: Step[], line: string): void => {
    const [, sigil = "", rest = ""] = /^([$><=!?&@~+^]j?)(?: (.*))?$/.exec(line) ?? [];
    if (sigil === "$") {
      call = { kind: "call", args: argsOf(rest), out: "", err: "", log: "", code: 0 };
      steps.push(call);
    } else if (sigil[0] === "<") steps.push({ kind: "seed", text: `${textOf(sigil, rest)}\n` });
    else if (sigil[0] === "=") steps.push({ kind: "store", text: rest === "absent" ? null : `${textOf(sigil, rest)}\n` });
    else if (sigil === "&") {
      const [, name = "", value = ""] = /^(\w+)=(.*)$/.exec(rest) ?? [];
      if (name === "") throw new Error("not a variable and its value");
      steps.push({ kind: "env", name, value });
    } else if (sigil === "@" && /^\d+$/.test(rest)) steps.push({ kind: "clock", ms: rest });
    else if (call === undefined || steps.at(-1) !== call) throw new Error("no step, and no call before it to say more of");
    else if (sigil[0] === ">") call.out += `${textOf(sigil, rest)}\n`;
    else if (sigil[0] === "!") call.err += `${textOf(sigil, rest)}\n`;
    else if (sigil === "+") call.log += `${rest}\n`;
    else if (sigil === "?" && /^\d+$/.test(rest)) call.code = Number(rest);
    else if (sigil === "~" && /^[A-Z]-[A-Z-]+$/.test(rest)) call.stops = rest;
    else if (sigil === "^" && / ./.test(rest)) {
      call.dies = { file: rest.slice(0, rest.indexOf(" ")), line: rest.slice(rest.indexOf(" ") + 1) };
      call.code = KILLED;
    } else throw new Error("not a step");
  };
  for (const [i, line] of text.split("\n").entries()) {
    try {
      if (line.startsWith("# case: ")) runs.cases.push({ name: line.slice(8), steps: [] });
      else if (line !== "" && !line.startsWith("#")) {
        const last = runs.cases.at(-1);
        if (last === undefined) head(line);
        else step(last.steps, line);
      }
    } catch (e) {
      throw new Error(`runs.txt:${i + 1}: ${JSON.stringify(line)}: ${(e as Error).message}`);
    }
  }
  const missing = targets.filter((t) => !runs.apps.has(t));
  if (runs.bin === "" || runs.store === "" || missing.length > 0 || runs.cases.length === 0)
    throw new Error(`runs.txt: needs \`bin\`, \`store\`, a case, and an app for each target${missing.map((t) => `, ${t} too`).join("")}`);
  return runs;
}

/**
 * Whether a case begins with a store as an earlier build left it, and holds another that a call makes of it to its bytes:
 * then a new build reads the old form, and writes what an old one reads. `part`: both stores have it.
 */
export function holdsForm(cases: Case[], part = ""): boolean {
  return cases.some(({ steps }) => {
    let seed: string | undefined;
    return steps.some((s) => {
      if (s.kind === "seed") seed = s.text.includes(part) ? s.text : undefined;
      return s.kind === "store" && seed !== undefined && s.text !== null && s.text !== seed && s.text.includes(part);
    });
  });
}

/** What the store of an app has when something of it can wait. */
const KERNEL = '"kernel":{';

/** The variable by which an app is told something: `BOOK_SHELF_STORE`, `_7_UP_STORE`. */
export const variableOf = (bin: string, name: string): string => `${bin.toUpperCase().replace(/[-.]/g, "_").replace(/^\d/, "_$&")}_${name}`;

/** Runs the executable with these arguments in a directory, with these variables, and kills it once it is to die. */
export type Shell = (args: string[], cwd: string, env: Record<string, string>, dies?: () => boolean) => Promise<Ran>;

const quoted = (text: string | null): string => (text === null ? "no file" : JSON.stringify(text));

/** The first step of a case where the app does something else; undefined when it does as the case says. */
async function play(c: Case, { bin, store, cases: all }: Runs, shell: Shell): Promise<string | undefined> {
  const dir = mkdtempSync(join(tmpdir(), "corpus-app-"));
  const path = join(dir, store);
  const clock = join(dir, ".clock");
  const env: Record<string, string> = {};
  /** The store as the case has put it there. */
  let seed = "";
  const logged = (): string => {
    const log = join(dir, env[variableOf(bin, "LOG")] ?? "");
    return log !== dir && existsSync(log) ? readFileSync(log, "utf8") : "";
  };
  try {
    for (const s of c.steps) {
      if (s.kind === "seed") {
        mkdirSync(join(path, ".."), { recursive: true });
        writeFileSync(path, s.text, { mode: 0o600 });
        seed = s.text;
      } else if (s.kind === "store") {
        const held = existsSync(path) ? readFileSync(path, "utf8") : null;
        if (held !== s.text) return `the store is ${quoted(held)}, not ${quoted(s.text)}`;
      } else if (s.kind === "env") env[s.name] = s.value;
      else if (s.kind === "clock") {
        writeFileSync(clock, s.ms);
        env[variableOf(bin, "CLOCK")] = clock;
      } else {
        const before = logged();
        const { dies } = s;
        const has = ({ file, line }: NonNullable<typeof dies>): boolean =>
          existsSync(join(dir, file)) && `\n${readFileSync(join(dir, file), "utf8")}`.includes(`\n${line}`);
        const ran = await shell(s.args, dir, env, dies && (() => has(dies)));
        const call = JSON.stringify(s.args);
        if (ran.out !== s.out) return `${call} prints ${quoted(ran.out)}, not ${quoted(s.out)}`;
        // What it says of a stop is each language's own, but for the code.
        if (s.stops !== undefined && new RegExp(`^error: ${s.stops}: .+\n$`).test(ran.err)) ran.err = s.err;
        if (ran.err !== s.err) return `${call} says ${quoted(ran.err)} on standard error, not ${quoted(s.err)}`;
        if (ran.code !== s.code) return `${call} ends with ${ran.code}, not ${s.code}`;
        const log = logged();
        if (log !== before + s.log) return `the log is ${quoted(log)}, not ${quoted(before + s.log)}`;
      }
    }
    const left = existsSync(path) ? readFileSync(path, "utf8") : seed;
    if (left !== seed && left.includes(KERNEL) && !holdsForm(all, KERNEL))
      return "the store has a `kernel`, and no case begins with one (`<`) and holds what a call makes of it (`=`)";
    // What stands beside the store and the log of its calls have what the store has.
    const own = [basename(path), env[variableOf(bin, "LOG")]].filter((name) => name !== undefined);
    const open = openToOthers(existsSync(dirname(path)) ? dirname(path) : dir);
    const [first] = open.filter((said) => own.some((name) => said.startsWith(name)));
    return first && `others than its owner may open a file: ${first}`;
  } finally {
    rmSync(dir, { recursive: true });
  }
}

/**
 * So many cases of all apps are played at once, each a process of the app in a directory of its own: more than a machine has
 * cores, for most of one that calls the outside is waiting.
 */
const AT_ONCE = 16;
const cases = new Pool(AT_ONCE);

/** Every case in which the app does something else, a line each. */
export async function playAll(runs: Runs, shell: Shell, pool = cases): Promise<string[]> {
  const played = runs.cases.map(async (c) => ({ name: c.name, wrong: await pool.run(0, () => play(c, runs, shell)) }));
  return (await Promise.all(played)).flatMap(({ name, wrong }) => (wrong === undefined ? [] : [`runs.txt, ${name}: ${wrong}`]));
}
