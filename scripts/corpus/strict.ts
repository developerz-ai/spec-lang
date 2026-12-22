// What a strict reader of a target's language says of the programs printed in it: its type checker and its linter, as
// the printed projects configure them. A program that behaves right can still be one nobody would take.
import { copyFileSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { keep } from "./files.ts";
import { lastLines } from "./judge.ts";
import type { Ran } from "./process.ts";

/** Runs a command in a directory and counts what it cost. */
export type Runner = (command: string[], cwd: string) => Promise<Ran>;

/** By program, what is wrong with it: a program without complaints is not in it. */
export type Complaints = Map<string, string[]>;

/** Asks about the programs `names` of the batch project at `project`. */
export type Reader = (project: string, names: string[], run: Runner) => Promise<Complaints>;

/** The targets whose language has such tools. */
export const READERS: Record<string, Reader> = { ts: typescript };

/**
 * One type check for all programs, since most of its time goes to what they share, and the linter once for each, since
 * every program brings its own configuration. The tools are the ones a printed project pins.
 */
async function typescript(project: string, names: string[], run: Runner): Promise<Complaints> {
  const [first] = names;
  if (first === undefined) return new Map();
  for (const f of ["package.json", "bun.lock"]) copyFileSync(join(project, first, f), join(project, f));
  const installed = await run(["bun", "install", "--frozen-lockfile", "--silent"], project);
  if (installed.code !== 0) throw new Error(`ts: \`bun install\` failed\n${lastLines(installed.err, 15).join("\n")}`);
  const include = names.flatMap((n) => [`${n}/src/**/*.ts`, `${n}/test/**/*.ts`]);
  keep(join(project, "tsconfig.json"), JSON.stringify({ extends: `./${first}/tsconfig.json`, include }));

  const tool = (name: string, ...args: string[]) => ["bunx", "--no-install", name, ...args];
  const lint = tool("biome", "check", "--colors=off", "--error-on-warnings", ".");
  const [types, ...lints] = await Promise.all([
    run(tool("tsc", "--noEmit", "--pretty", "false", "-p", "."), project),
    ...names.map((n) => run(lint, join(project, n))),
  ]);
  const complaints = typeErrors(types.out);
  if (types.code !== 0 && complaints.size === 0) throw new Error(`ts: \`tsc\` failed\n${lastLines(types.err || types.out, 15).join("\n")}`);
  for (const [i, name] of names.entries()) {
    const said = lints[i];
    if (said !== undefined && said.code !== 0) add(complaints, name, lastLines(said.err || said.out, 25));
  }
  return complaints;
}

/** The errors of a type check of a batch project: `f01-records/src/m.ts(3,5): error TS2322: ...`. */
export function typeErrors(output: string): Complaints {
  const complaints: Complaints = new Map();
  for (const line of output.split("\n")) {
    const [, program, error] = /^([^/\s]+)\/(\S+\(\d+,\d+\): error .*)$/.exec(line) ?? [];
    if (program !== undefined && error !== undefined) add(complaints, program, [error]);
  }
  return complaints;
}

function add(complaints: Complaints, program: string, lines: string[]): void {
  complaints.set(program, [...(complaints.get(program) ?? []), ...lines]);
}

/** What a result depends on besides the printed files: how a target's programs are read. */
export const readerKey = (target: string): string => (target in READERS ? readFileSync(import.meta.path, "utf8") : "");
