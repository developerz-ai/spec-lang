// What the interpreter costs, in instructions of the processor, against a budget: the gate's leg `speed`.
// Usage: bun scripts/speed/run.ts [--fix]. What is counted, and why not seconds: README.md.
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { capture, RUN_LIMITS } from "../corpus/process.ts";
import { Tree } from "../gate/inputs.ts";
import { toolchain } from "../gate/toolchain.ts";
import { asked } from "../lib/asked.ts";
import { ROOT } from "../lib/files.ts";

/** Millions of instructions, by what is counted. */
export type Budget = Record<string, number>;

const TABLE = join(ROOT, "scripts/speed/budget.json");
/** One thread, for the others would wait for each other; and few samples, for the count takes fifty times as long as the run. */
const FEW = ["--jobs", "1", "--no-mends", "--traces", "8", "--runs", "8"];
/** Each on a cache of its own, which nothing is in before. */
const COUNTS: Record<string, { of: string; again: boolean }> = {
  platformer: { of: "platformer", again: false },
  sheet: { of: "sheet", again: false },
  "sheet, nothing changed": { of: "sheet", again: true },
};
/** What a build of another machine may differ in, and what one change may cost without a word. */
const MARGIN = 1.1;
/** So much below its budget, a program holds nothing any more. */
const LOOSE = 0.8;

/** The number in cachegrind's `I refs: 1,234,567`. */
export function counted(report: string): number | undefined {
  const digits = /I\s+refs:\s+([\d,]+)/.exec(report)?.[1];
  return digits === undefined ? undefined : Number(digits.replaceAll(",", ""));
}

/** A line for each program, and whether it is inside of its budget. One that has none is not. */
export function judged(budget: Budget, cost: Budget): { line: string; holds: boolean }[] {
  return Object.entries(cost).map(([name, now]) => {
    const most = budget[name];
    if (most === undefined) return { line: `${name}: ${now} M instructions, and no budget`, holds: false };
    const share = `${name}: ${now} M instructions, ${((100 * now) / most).toFixed(0)} % of its budget of ${most} M`;
    if (now > most * MARGIN) return { line: `${share}: it costs more`, holds: false };
    return now < most * LOOSE ? { line: `${share}: it costs less, so hold that`, holds: false } : { line: share, holds: true };
  });
}

/** The binary that is counted, built as CI builds it. Why another build says nothing: README.md. */
async function binary(): Promise<string> {
  // Not SPEC_LANG by itself: bin/check gives every leg the incremental build of this machine.
  if (process.env.CARGO_INCREMENTAL === "0") return toolchain(new Tree());
  // Where bin/tidy finds it.
  const target = join(ROOT, "src/target/tmp/speed/target");
  console.error("building spec-lang as CI does ...");
  const build = Bun.spawn(["cargo", "build", "--quiet", "-p", "spec-lang-cli", "--target-dir", target], {
    cwd: join(ROOT, "src"),
    env: { ...process.env, CARGO_INCREMENTAL: "0" },
    stdout: "inherit",
    stderr: "inherit",
  });
  if ((await build.exited) !== 0) throw new Error("the toolchain does not build");
  return join(target, "debug/spec-lang");
}

async function cost(binary: string, name: string): Promise<number> {
  const { of, again } = COUNTS[name] ?? { of: name, again: false };
  const cache = mkdtempSync(join(tmpdir(), "speed-"));
  const count = ["valgrind", "--tool=cachegrind", "--cache-sim=no", "--cachegrind-out-file=/dev/null"];
  const run = (before: string[]) => capture([...before, binary, "test", `pocs/${of}/src`, ...FEW], RUN_LIMITS, { SPEC_LANG_CACHE: cache });
  try {
    if (again) await run([]);
    const ran = await run(count);
    const instructions = counted(ran.err);
    if (ran.code !== 0 || instructions === undefined) throw new Error(`${name}: exit ${ran.code}\n${ran.err.slice(-2000)}`);
    return Math.round(instructions / 1e6);
  } finally {
    rmSync(cache, { recursive: true });
  }
}

async function main(): Promise<number> {
  const budget = JSON.parse(readFileSync(TABLE, "utf8")) as Budget;
  const built = await binary();
  const costs = await Promise.all(Object.keys(COUNTS).map(async (name) => [name, await cost(built, name)] as const));
  const now = Object.fromEntries(costs);
  if (process.argv.includes("--fix")) {
    writeFileSync(TABLE, `${JSON.stringify(now, null, 2)}\n`);
    return 0;
  }
  const all = judged(budget, now);
  for (const { line } of all) console.log(line);
  asked(all.length, "costs");
  if (all.every(({ holds }) => holds)) return 0;
  console.error("what it costs now becomes the budget with: bun scripts/speed/run.ts --fix");
  return 1;
}

if (import.meta.main) {
  try {
    process.exitCode = await main();
  } catch (e) {
    console.error(`speed: ${(e as Error).message}`);
    process.exitCode = 2;
  }
}
