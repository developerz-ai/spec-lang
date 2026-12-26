// What a trace that never ends takes of the memory before it is stopped, and one that is only long: the gate's leg `room`.
// Usage: bun scripts/room/run.ts. Which programs, and why a cap: README.md.
import { capture, type Limits, type Ran, RUN_LIMITS } from "../corpus/process.ts";
import { Tree } from "../gate/inputs.ts";
import { toolchain } from "../gate/toolchain.ts";
import { asked } from "../lib/asked.ts";

const PROGRAMS = "scripts/room/programs";
/** GB. What a machine of 16 has for one check, with another one beside it. */
const MEMORY = 4;
/** Who is asked, each with the threads it takes by itself. */
const SIDES = {
  engine: ["test", "--no-cache", "--json"],
  evaluator: ["lir", "--eval", "--json"],
  // `--check`: it writes no ledger beside the program.
  prover: ["prove", "--check", "--json"],
  // The engine on a law that holds. A trace for each thread is enough: every one of them is long.
  sound: ["test", "--no-cache", "--json", "--traces", "16"],
};
type Side = keyof typeof SIDES;
/**
 * The evaluator, which `test` does not use, is asked for one. `each_other` takes it half a minute a thread, for it looks
 * through all deliveries at each, and `runs` half a gigabyte, for it copies a list whole at each write.
 */
const RUNS: [string, Side][] = [
  ["each_other", "engine"],
  ["map", "engine"],
  ["map", "evaluator"],
  ["runs", "engine"],
  ["runs", "prover"],
  ["dashboard", "sound"],
];

/**
 * What is wrong with an answer, if anything is: a trace without an end has to be stopped by the limit on its steps. `prove`
 * draws no trace in which something happens that nobody calls, so it has to say what it knows of the law. A program that is
 * sound has to be green.
 */
export function wrong(ran: Pick<Ran, "code" | "out" | "err" | "ended">, side: Side = "engine"): string | undefined {
  if (ran.ended !== undefined) return ran.err.trim().split("\n").at(-1) ?? ran.ended;
  if (ran.out === "") return `exit ${ran.code} without an answer: ${ran.err.trim().slice(-300)}`;
  if (side === "prover")
    return /"laws":\[\{[^\]]*"level":/.test(ran.out) ? undefined : `nothing is said of the law: ${ran.out.slice(0, 300)}`;
  if (side === "sound") return ran.code === 0 ? undefined : `a law that holds is red: ${ran.out.slice(0, 300)}`;
  return /"limit":"kept"/.test(ran.out) ? undefined : `it was not stopped for what its steps hold: ${ran.out.slice(0, 300)}`;
}

async function main(): Promise<number> {
  const spec = await toolchain(new Tree());
  const limits: Limits = { ...RUN_LIMITS, memory: MEMORY };
  let red = 0;
  // One after another: each takes every thread there is.
  for (const [program, side] of RUNS) {
    const why = wrong(await capture([spec, ...SIDES[side], `${PROGRAMS}/${program}.slg`], limits), side);
    if (why !== undefined) red++;
    console.log(`${why === undefined ? "ok  " : "RED "} ${program}, ${side}${why === undefined ? "" : `: ${why}`}`);
  }
  asked(RUNS.length, "long traces");
  return red === 0 ? 0 : 1;
}

if (import.meta.main) {
  try {
    process.exitCode = await main();
  } catch (e) {
    console.error(`room: ${(e as Error).message}`);
    process.exitCode = 2;
  }
}
