// `runs.txt`: what the app of a program does at a shell, byte for byte (README.md: what an app does). Every target's
// app is held against the same bytes, so what one of them stored each of the others reads.
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import type { Ran } from "./process.ts";

/** One call of the executable, and what a user sees of it. */
export type Call = { kind: "call"; args: string[]; out: string; err: string; code: number; stops?: string };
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
    const [, sigil = "", rest = ""] = /^([$><=!?&@~]j?)(?: (.*))?$/.exec(line) ?? [];
    if (sigil === "$") {
      call = { kind: "call", args: argsOf(rest), out: "", err: "", code: 0 };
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
    else if (sigil === "?" && /^\d+$/.test(rest)) call.code = Number(rest);
    else if (sigil === "~" && /^[A-Z]-[A-Z-]+$/.test(rest)) call.stops = rest;
    else throw new Error("not a step");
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

/** The variable by which an app is told something: `BOOK_SHELF_STORE`. */
export const variableOf = (bin: string, name: string): string => `${bin.toUpperCase().replaceAll("-", "_")}_${name}`;

/** Runs the executable with these arguments in a directory, with these variables. */
export type Shell = (args: string[], cwd: string, env: Record<string, string>) => Promise<Ran>;

const quoted = (text: string | null): string => (text === null ? "no file" : JSON.stringify(text));

/** The first step of a case where the app does something else; undefined when it does as the case says. */
async function play(c: Case, { bin, store }: Runs, shell: Shell): Promise<string | undefined> {
  const dir = mkdtempSync(join(tmpdir(), "corpus-app-"));
  const path = join(dir, store);
  const clock = join(dir, ".clock");
  const env: Record<string, string> = {};
  try {
    for (const s of c.steps) {
      if (s.kind === "seed") {
        mkdirSync(join(path, ".."), { recursive: true });
        writeFileSync(path, s.text);
      } else if (s.kind === "store") {
        const held = existsSync(path) ? readFileSync(path, "utf8") : null;
        if (held !== s.text) return `the store is ${quoted(held)}, not ${quoted(s.text)}`;
      } else if (s.kind === "env") env[s.name] = s.value;
      else if (s.kind === "clock") {
        writeFileSync(clock, s.ms);
        env[variableOf(bin, "CLOCK")] = clock;
      } else {
        const ran = await shell(s.args, dir, env);
        const call = JSON.stringify(s.args);
        if (ran.out !== s.out) return `${call} prints ${quoted(ran.out)}, not ${quoted(s.out)}`;
        // What it says of a stop is each language's own, but for the code.
        if (s.stops !== undefined && new RegExp(`^error: ${s.stops}: .+\n$`).test(ran.err)) ran.err = s.err;
        if (ran.err !== s.err) return `${call} says ${quoted(ran.err)} on standard error, not ${quoted(s.err)}`;
        if (ran.code !== s.code) return `${call} ends with ${ran.code}, not ${s.code}`;
      }
    }
    return undefined;
  } finally {
    rmSync(dir, { recursive: true });
  }
}

/** Every case in which the app does something else, a line each. */
export async function playAll(runs: Runs, shell: Shell): Promise<string[]> {
  const said: string[] = [];
  for (const c of runs.cases) {
    const wrong = await play(c, runs, shell);
    if (wrong !== undefined) said.push(`runs.txt, ${c.name}: ${wrong}`);
  }
  return said;
}
