// From a save to the first error: the same mistakes in the to-do app as spec-lang and as four projects written by hand.
// Usage: bin/loop --help. What is measured and what the numbers do not say: README.md.
import { cpSync, existsSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { availableParallelism } from "node:os";
import { join } from "node:path";
import { parseArgs } from "node:util";
import { Tree } from "../gate/inputs.ts";
import { toolchain } from "../gate/toolchain.ts";
import { ROOT } from "../lib/files.ts";
import { type Edit, MISTAKES, SIDES, type Side } from "./mistakes.ts";

const HELP = `Usage: bin/loop [${SIDES.join("|")}]... [--runs N] [--json]

Plants the same mistakes in copies of the to-do app under tmp/loop, each project built and green before, and runs what
its author would after a save: types, then the tests. Prints the seconds until the first line that says what is wrong.

  --runs N   so often each, and the median counts (default: 1)
  --json     one object per mistake and side

SPEC_LANG=<binary> measures that binary. Exit 0 when every mistake was found, 1 when a side missed one, 2 on usage.`;

type Step = string[];
/** `after`: what runs after a save, up to the first step that fails. `says`: a line that names what is wrong. */
type Project = { from: string; ready: Step[]; after: Step[]; says: RegExp; env?: Record<string, string> };

const COPIES = join(ROOT, "tmp/loop");
const OUT = "pocs/todo-app/out";
/** Without a number `make` starts a compiler for every file there is. */
const JOBS = process.env.CMAKE_BUILD_PARALLEL_LEVEL || String(availableParallelism());
const RUBY_TESTS = 'Dir["test/**/*_test.rb"].sort.each { |file| require File.expand_path(file) }';

function projects(binary: string): Record<Side, Project> {
  return {
    "spec-lang": {
      from: "pocs/todo-app/src",
      ready: [],
      after: [[binary, "test", "."]],
      says: /^\s*(error\[|FAIL\b)/,
      env: { SPEC_LANG_CACHE: join(COPIES, "cache") },
    },
    bun: {
      from: `${OUT}/bun`,
      ready: [["bun", "install", "--frozen-lockfile"]],
      after: [
        ["bunx", "tsc", "--noEmit", "-p", "."],
        ["bun", "test", "--timeout", "60000"],
      ],
      says: /error TS|^\(fail\)|^error/,
    },
    ruby: {
      from: `${OUT}/ruby`,
      ready: [["bundle", "install", "--quiet"]],
      after: [["bundle", "exec", "ruby", "-w", "-Ilib", "-Itest", "-e", RUBY_TESTS]],
      says: /syntax error|Error:|Failure:/,
    },
    rust: {
      from: `${OUT}/rust`,
      ready: [],
      after: [["cargo", "test", "--locked"]],
      says: /^error|panicked at/,
      // As on the machine of an author: CI turns the incremental state off.
      env: { CARGO_TARGET_DIR: join(COPIES, "rust/target"), CARGO_INCREMENTAL: "1" },
    },
    cpp: {
      from: `${OUT}/cpp`,
      ready: [["cmake", "-S", ".", "-B", "build", "-DCMAKE_BUILD_TYPE=Debug"]],
      after: [
        ["cmake", "--build", "build", "--parallel", JOBS],
        ["ctest", "--test-dir", "build", "--output-on-failure"],
      ],
      says: /error:|\*\*\*Failed/,
    },
  };
}

/** Seconds: until the first line that says what is wrong, until the end, and of the processor. */
type Took = { first?: number; end: number; cpu: number; line?: string; code: number };

/** Runs `steps` up to the first that fails, and watches for a line that `says` what is wrong. */
export async function watched(steps: Step[], cwd: string, says: RegExp, env: Record<string, string> = {}): Promise<Took> {
  const began = performance.now();
  const now = () => (performance.now() - began) / 1000;
  const took: Took = { end: 0, cpu: 0, code: 0 };
  const read = async (stream: ReadableStream<Uint8Array>) => {
    const text = new TextDecoder();
    let rest = "";
    for await (const part of stream) {
      const lines = (rest + text.decode(part, { stream: true })).split("\n");
      rest = lines.pop() ?? "";
      const line = took.line === undefined ? lines.find((l) => says.test(l)) : undefined;
      if (line !== undefined) Object.assign(took, { first: now(), line: line.trim() });
    }
    if (took.line === undefined && says.test(rest)) Object.assign(took, { first: now(), line: rest.trim() });
  };
  for (const command of steps) {
    const child = Bun.spawn(command, {
      cwd,
      env: { ...process.env, NO_COLOR: "1", ...env },
      stdin: "ignore",
      stdout: "pipe",
      stderr: "pipe",
    });
    await Promise.all([read(child.stdout), read(child.stderr)]);
    took.code = await child.exited;
    took.cpu += Number(child.resourceUsage()?.cpuTime.total ?? 0) / 1e6;
    if (took.code !== 0) break;
  }
  took.end = now();
  return took;
}

export const median = (xs: number[]): number => xs.toSorted((a, b) => a - b)[Math.floor(xs.length / 2)] ?? Number.NaN;

/** `text` with the mistake in it: what it replaces stands there exactly once, or the app has changed since. */
export function planted(text: string, edit: Edit): string {
  if (text.split(edit.is).length !== 2) throw new Error(`${edit.file}: \`${edit.is}\` is not there exactly once`);
  return text.replace(edit.is, () => edit.becomes);
}

type Row = { mistake: string; side: Side; first: number; end: number; cpu: number; line: string };

async function measure(side: Side, project: Project, runs: number): Promise<Row[]> {
  const dir = join(COPIES, side);
  // What was built there stays: nobody measures a first build.
  cpSync(join(ROOT, project.from), dir, { recursive: true, preserveTimestamps: true });
  const green = async (steps: Step[]) => {
    const took = await watched(steps, dir, project.says, project.env);
    if (took.code !== 0) throw new Error(`${side}: not green without a mistake: ${took.line ?? `exit ${took.code}`}`);
  };
  await green([...project.ready, ...project.after]);
  const rows: Row[] = [];
  for (const { name, edits } of MISTAKES) {
    const path = join(dir, edits[side].file);
    const text = readFileSync(path, "utf8");
    const wrong = planted(text, edits[side]);
    const all: Took[] = [];
    for (let i = 0; i < runs; i++) {
      writeFileSync(path, wrong);
      all.push(await watched(project.after, dir, project.says, project.env));
      writeFileSync(path, text);
      await green(project.after);
    }
    const of = (key: "first" | "end" | "cpu") => median(all.map((t) => t[key] ?? Number.POSITIVE_INFINITY));
    rows.push({ mistake: name, side, first: of("first"), end: of("end"), cpu: of("cpu"), line: all[0]?.line ?? "" });
  }
  return rows;
}

const seconds = (n: number): string => (Number.isFinite(n) ? n.toFixed(3) : "missed");

/** One row per mistake: seconds to the first error, and to the end behind it. */
export function table(rows: Row[], sides: Side[]): string {
  const cell = (mistake: string, side: Side) => {
    const row = rows.find((r) => r.mistake === mistake && r.side === side);
    return row === undefined ? "" : `${seconds(row.first)} (${seconds(row.end)})`;
  };
  const head = [`| Mistake | ${sides.join(" | ")} |`, `|---|${sides.map(() => "---|").join("")}`];
  return [...head, ...MISTAKES.map((m) => `| ${m.name}: ${m.says} | ${sides.map((s) => cell(m.name, s)).join(" | ")} |`)].join("\n");
}

async function main(): Promise<number> {
  const options = { help: { type: "boolean", short: "h" }, runs: { type: "string", default: "1" }, json: { type: "boolean" } } as const;
  const { values, positionals } = parseArgs({ allowPositionals: true, options });
  const wrong = positionals.filter((p) => !(SIDES as readonly string[]).includes(p));
  const runs = Number(values.runs);
  if (values.help || wrong.length > 0 || !(runs >= 1)) {
    console.log(HELP);
    return values.help ? 0 : 2;
  }
  const sides = SIDES.filter((s) => positionals.length === 0 || positionals.includes(s));
  const of = projects(sides.includes("spec-lang") ? await toolchain(new Tree()) : "");
  // Its passes are of the last run's binary, and the first run here must not find them.
  if (existsSync(join(COPIES, "cache"))) rmSync(join(COPIES, "cache"), { recursive: true });
  const rows: Row[] = [];
  // One after another: each has the machine for itself, as after a save.
  for (const side of sides) rows.push(...(await measure(side, of[side], runs)));
  console.log(values.json ? rows.map((r) => JSON.stringify(r)).join("\n") : table(rows, sides));
  return rows.every((r) => Number.isFinite(r.first)) ? 0 : 1;
}

if (import.meta.main) {
  try {
    process.exitCode = await main();
  } catch (e) {
    console.error(`bin/loop: ${(e as Error).message}`);
    process.exitCode = 2;
  }
}
