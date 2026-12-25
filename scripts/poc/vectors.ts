// Asks every program of a proof of concept the questions whose answers are known from outside the project: vectors/*.txt
// (transcript.ts has the format), the programs from poc.json.
// Usage, in the POC's folder: bun ../../scripts/poc/vectors.ts [--only rust,cpp]
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { parseArgs } from "node:util";
import { asked } from "../lib/asked.ts";
import { readPoc } from "../lib/pocs.ts";
import { type Case, parseTranscript, type Run } from "./transcript.ts";

/** One run that takes longer is taken for a hang. */
const LIMIT_MS = 60_000;

export type Answer = { stdout: string; stderr: string; exit: number | null };

/** What is wrong with an answer, or null. */
export function wrong(run: Run, got: Answer): string | null {
  for (const [what, want, have] of [
    ["stdout", run.stdout, got.stdout],
    ["stderr", run.stderr, got.stderr],
    ["exit", run.exit, got.exit],
  ] as const) {
    if (want !== have) return `${what} want ${JSON.stringify(want)}\n${what} got  ${JSON.stringify(have)}`;
  }
  return null;
}

async function ask(exe: string, run: Run, cwd: string): Promise<Answer> {
  const env = { PATH: process.env.PATH ?? "/usr/bin:/bin", HOME: process.env.HOME ?? "/tmp", LANG: "C.UTF-8" };
  const child = Bun.spawn([exe, ...run.args], {
    cwd,
    env,
    stdin: Buffer.from(run.stdin),
    stdout: "pipe",
    stderr: "pipe",
    timeout: LIMIT_MS,
  });
  const [stdout, stderr] = await Promise.all([new Response(child.stdout).text(), new Response(child.stderr).text()]);
  await child.exited;
  return { stdout, stderr, exit: child.exitCode };
}

/** Runs one case in a folder of its own; what went wrong first, or null. */
export async function judge(exe: string, c: Case): Promise<string | null> {
  const cwd = mkdtempSync(join(tmpdir(), "vectors-"));
  try {
    for (const run of c.runs) {
      const bad = wrong(run, await ask(exe, run, cwd));
      if (bad) return `${c.file}:${run.line} ${c.name}: ${JSON.stringify(run.args)}\n${bad}`.replaceAll("\n", "\n    ");
    }
    return null;
  } finally {
    rmSync(cwd, { recursive: true });
  }
}

export function readCases(dir: string): Case[] {
  const files = readdirSync(join(dir, "vectors"))
    .filter((f) => f.endsWith(".txt"))
    .sort();
  const cases = files.flatMap((f) => parseTranscript(`vectors/${f}`, readFileSync(join(dir, "vectors", f), "utf8")));
  if (cases.length === 0) throw new Error("vectors/ holds no case: nothing would be judged");
  return cases;
}

async function main(): Promise<number> {
  const { values } = parseArgs({ options: { only: { type: "string" } } });
  const dir = resolve(".");
  const { programs } = readPoc(dir);
  const names = values.only?.split(",") ?? Object.keys(programs);
  if (names.length === 0) throw new Error('poc.json names no "programs"');
  const cases = readCases(dir);

  for (const name of names) {
    const exe = programs[name];
    if (exe === undefined) throw new Error(`no program ${name}: one of ${Object.keys(programs).join(", ")}`);
    if (!existsSync(join(dir, exe))) throw new Error(`${exe} is not built`);
  }
  const reports = names.map(async (name) => {
    const started = performance.now();
    const bad: string[] = [];
    for (const c of cases) bad.push(...[await judge(join(dir, programs[name] as string), c)].filter((b) => b !== null));
    return { name, bad, ms: performance.now() - started };
  });
  asked(cases.length * names.length, "cases with known answers");
  let red = false;
  for (const { name, bad, ms } of await Promise.all(reports)) {
    red ||= bad.length > 0;
    const right = `${cases.length - bad.length} of ${cases.length} cases`;
    console.log(`  ${bad.length > 0 ? "✗" : "✔"} ${name}: ${right}, ${(ms / 1000).toFixed(1)}s`);
    for (const b of bad) console.log(`    ${b}`);
  }
  return red ? 1 : 0;
}

if (import.meta.main) {
  try {
    process.exit(await main());
  } catch (e) {
    console.error(`vectors: ${(e as Error).message}`);
    process.exit(1);
  }
}
