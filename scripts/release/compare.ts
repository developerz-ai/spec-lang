// What the same work costs with several binaries of the toolchain: README.md, The allocator on Linux. Whether they say the same is
// asked with src/bin/same. Usage: bun scripts/release/compare.ts [--runs 5] [--only <program>] [--limit 1.5] <name>=<spec-lang>...
//   --limit N   red when the first binary takes more than N times as long as the second, with every core
import { availableParallelism } from "node:os";
import { resolve } from "node:path";
import { parseArgs } from "node:util";
import { ROOT } from "../lib/files.ts";

/** Whole programs, of which each keeps a core busy for seconds. */
const PROGRAMS = ["sheet", "platformer", "chess"];

type Run = { cpu: number; wall: number; memory: number };

export function median(all: number[]): number {
  return all.toSorted((a, b) => a - b)[Math.floor(all.length / 2)] ?? Number.NaN;
}

/** The middle one, with the least and the most: `1.20 (1.10 to 1.90)`. */
export const middle = (all: number[]): string =>
  `${median(all).toFixed(2)} (${Math.min(...all).toFixed(2)} to ${Math.max(...all).toFixed(2)})`;

/** What is wrong when the first takes more than `limit` times as long as the second; one that was not measured is wrong too. */
export function tooSlow(first: number[], second: number[], limit: number): string | undefined {
  const times = median(first) / median(second);
  return times <= limit ? undefined : `${times.toFixed(2)} times as long, and ${limit} is the most`;
}

function run(binary: string, program: string, jobs: number): Run {
  const command = [binary, "test", `pocs/${program}/src`, "--no-cache", "--jobs", String(jobs)];
  const start = performance.now();
  const { exitCode, stderr, resourceUsage } = Bun.spawnSync(command, { cwd: ROOT });
  const wall = (performance.now() - start) / 1000;
  if (exitCode !== 0) throw new Error(`${command.join(" ")} ended with ${exitCode}: ${stderr}`);
  return { cpu: Number(resourceUsage.cpuTime.total) / 1e6, wall, memory: resourceUsage.maxRSS / 1e6 };
}

if (import.meta.main) {
  const { values, positionals } = parseArgs({
    args: process.argv.slice(2),
    allowPositionals: true,
    options: { runs: { type: "string", default: "5" }, only: { type: "string" }, limit: { type: "string" } },
  });
  const binaries = positionals.map((p) => p.split("=")).map(([name = "", path = ""]) => ({ name, path: resolve(path) }));
  const [first, second] = binaries;
  if (first === undefined || second === undefined) {
    console.error("usage: bun scripts/release/compare.ts [--runs 5] [--only <program>] [--limit 1.5] <name>=<spec-lang>...");
    process.exit(2);
  }
  const cores = availableParallelism();
  const red: string[] = [];
  console.log("| Program | Jobs | Binary | Processor, s | Clock, s | Memory at most, MB |\n|---|---|---|---|---|---|");
  for (const program of values.only ? [values.only] : PROGRAMS)
    for (const jobs of [1, cores]) {
      const all = new Map(binaries.map(({ name }) => [name, [] as Run[]]));
      // In turns, so that what else the machine does meets each of them alike.
      for (let i = 0; i < Number(values.runs); i++) for (const { name, path } of binaries) all.get(name)?.push(run(path, program, jobs));
      const of = (name: string, cost: keyof Run) => (all.get(name) ?? []).map((r) => r[cost]);
      for (const { name } of binaries) {
        const costs = (["cpu", "wall", "memory"] as const).map((cost) => middle(of(name, cost)));
        console.log(`| ${program} | ${jobs} | ${name} | ${costs.join(" | ")} |`);
      }
      const slow =
        values.limit && jobs === cores ? tooSlow(of(first.name, "wall"), of(second.name, "wall"), Number(values.limit)) : undefined;
      if (slow) red.push(`${program}: ${first.name} takes ${slow} of ${second.name}`);
    }
  for (const line of red) console.error(`error: ${line}`);
  process.exit(red.length > 0 ? 1 : 0);
}
