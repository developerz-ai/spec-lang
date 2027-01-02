// What a trace that never ends takes of the memory before it is stopped, and one that is only long: the gate's leg `room`.
// Usage: bun scripts/room/run.ts. Which programs, and why a cap: README.md.
import { capture, type Limits, type Ran, RUN_LIMITS } from "../corpus/process.ts";
import { Tree } from "../gate/inputs.ts";
import { toolchain } from "../gate/toolchain.ts";
import { asked } from "../lib/asked.ts";

const PROGRAMS = "scripts/room/programs";
/** GB. What a machine of 16 has for one check, with another one beside it. */
const MEMORY = 4;
/** Of those that hold: one for each thread is enough, for every one of them is long. */
const TRACES = 16;
/** Who is asked, each with the threads it takes by itself. */
const SIDES = {
  engine: ["test", "--no-cache", "--json"],
  evaluator: ["lir", "--eval", "--json"],
  // Of the law by its name: so it writes no ledger beside the program, and asks for none.
  prover: ["prove", "--json"],
  // The engine on a law that holds.
  sound: ["test", "--no-cache", "--json", "--traces", String(TRACES)],
};
type Side = keyof typeof SIDES;
/**
 * The evaluator, which `test` does not use, is asked for one. `each_other` takes it half a minute a thread, for it looks
 * through all deliveries at each, and `runs` half a gigabyte, for it copies a list whole at each write.
 */
const RUNS: [string, string, Side][] = [
  ["each_other", "few", "engine"],
  ["map", "few", "engine"],
  ["map", "few", "evaluator"],
  ["runs", "few", "engine"],
  ["runs", "few", "prover"],
  ["dashboard", "is_served", "sound"],
  ["record", "ends", "sound"],
];

type Diagnostic = { code: string; limit?: string; decl?: string };
type Answer = {
  /** Of the evaluator, which answers with a check on each line. */
  check?: string;
  status?: string;
  diagnostic?: Diagnostic;
  diagnostics?: Diagnostic[];
  result?: {
    checks?: { check: string; status: string; traces?: { judged: number } }[];
    laws?: { name: string; level: string }[];
  };
};

function answer(out: string): Answer | undefined {
  try {
    return JSON.parse(out) as Answer;
  } catch {
    return undefined;
  }
}

/**
 * What is wrong with an answer about `law`, `map.few`, if anything is: a trace without an end has to be red, stopped by the
 * limit on what its steps hold. `prove` draws no trace in which something happens that nobody calls, so it has to say that
 * it does not know of the law. One that holds has to be green, and tried.
 */
export function wrong(ran: Pick<Ran, "code" | "out" | "err" | "ended">, law: string, side: Side = "engine"): string | undefined {
  if (ran.ended !== undefined) return ran.err.trim().split("\n").at(-1) ?? ran.ended;
  if (ran.out === "") return `exit ${ran.code} without an answer: ${ran.err.trim().slice(-300)}`;
  const said = answer(ran.out);
  const but = `exit ${ran.code}: ${ran.out.slice(0, 300)}`;
  if (said === undefined) return `no answer in JSON, ${but}`;
  if (side === "prover") {
    const level = said.result?.laws?.find((l) => l.name === law)?.level;
    return ran.code === 0 && level === "unknown" ? undefined : `${law} is ${level ?? "not there"} and not unknown, ${but}`;
  }
  const checks = said.result?.checks ?? [];
  const check = said.check === law ? { status: said.status, traces: undefined } : checks.find((c) => c.check === law);
  if (side === "sound") {
    const held = ran.code === 0 && check?.status === "pass" && check.traces?.judged === TRACES;
    return held ? undefined : `a law that holds is not green on ${TRACES} traces, ${but}`;
  }
  const by = said.diagnostics ?? [said.diagnostic];
  const isStopped = by.some((d) => d?.code === "E-RUNTIME" && d.limit === "kept" && d.decl === law);
  if (ran.code === 1 && check?.status === "fail" && isStopped) return undefined;
  return `it was not stopped for what its steps hold, ${but}`;
}

async function main(): Promise<number> {
  const spec = await toolchain(new Tree());
  const limits: Limits = { ...RUN_LIMITS, memory: MEMORY };
  let red = 0;
  // One after another: each takes every thread there is.
  for (const [program, law, side] of RUNS) {
    const asks = [spec, ...SIDES[side], `${PROGRAMS}/${program}.slg`, ...(side === "prover" ? [law] : [])];
    const why = wrong(await capture(asks, limits), `${program}.${law}`, side);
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
