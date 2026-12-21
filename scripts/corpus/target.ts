// One target's side of the judge: print every program as one batch project, build the ones whose result is not known
// yet, run their checks.
//
// What a printed program reports is a function of its files, of what the batch shares and of the target's toolchain,
// so a result is kept under the hash of the three and an unchanged program is not built again.
import { existsSync, readFileSync, rmSync } from "node:fs";
import { join } from "node:path";
import { filesHash, filesUnder, keep, sync } from "./files.ts";
import { type Checks, differences, lastLines, objects, type Refusal, refusalProblems, sideChecks } from "./judge.ts";
import { lock } from "./lock.ts";
import { type Pool, shards } from "./pool.ts";
import { BUILD_LIMIT, capture, type Ran } from "./process.ts";
import type { Program } from "./programs.ts";
import type { Times } from "./times.ts";

/** Every printer, with the commands whose versions decide what its output does. */
export const TARGETS: Record<string, string[][]> = {
  rust: [["rustc", "-vV"]],
  ts: [["bun", "--revision"]],
  ruby: [["ruby", "-v"]],
  cpp: [
    ["c++", "--version"],
    ["cmake", "--version"],
  ],
};

/**
 * CMake starts the compiler through ccache where there is one: an object is a function of what ccache hashes. The
 * programs share a precompiled header, which ccache takes only with these two, and GCC only with the flag: no source
 * reads the time or a macro that the header defines for one program and not for another.
 */
const CXX_CACHE: Record<string, string> =
  Bun.which("ccache") === null
    ? {}
    : { CMAKE_CXX_COMPILER_LAUNCHER: "ccache", CCACHE_SLOPPINESS: "pch_defines,time_macros", CXXFLAGS: "-fpch-preprocess" };

/** What one side says of one program: empty `problems` is agreement. */
export type Side = { name: string; problems: string[]; outcome: "ran" | "known" | "refused" };

export type Run = {
  spec: string;
  work: string;
  force: boolean;
  pool: Pool;
  slots: number;
  times: Times;
  /** CPU seconds a program's checks took on a side when they last ran. */
  lastTime: (side: string, program: string) => number | undefined;
  engine: (p: Program) => Promise<Checks>;
};

/** A shard of a long program takes about this long (CPU seconds). */
const SHARD_SECONDS = 3;

/** The versions of a target's toolchain; it throws when a command of it does not run. */
export async function toolchainOf(target: string): Promise<string> {
  const versions = await Promise.all((TARGETS[target] ?? []).map(async (command) => ({ command, ran: await capture(command) })));
  for (const { command, ran } of versions) if (ran.code !== 0) throw new Error(`${target}: \`${command.join(" ")}\` does not run`);
  return versions.map((v) => v.ran.out).join("\n");
}

type Printed = { hash: Map<string, string>; refusals: Map<string, Refusal>; shared: string[]; own: Map<string, string[]> };

async function print(run: Run, target: string, programs: Program[], dir: string, versions: string): Promise<Printed> {
  rmSync(dir, { recursive: true, force: true });
  const named = programs.map((p) => `${p.name}=${p.path}`);
  const ran = await capture([run.spec, "build", "--batch", ...named, "--target", target, "--out", dir], BUILD_LIMIT);
  run.times.add(target, "print", ran.cost);
  const answers = objects(ran.out);
  if (answers.length !== programs.length) throw new Error(`${target}: nothing printed\n${lastLines(ran.err, 15).join("\n")}`);
  const refusals = new Map<string, Refusal>();
  for (const a of answers)
    if (a.status !== "printed") refusals.set(String(a.program), { codes: (a.codes as string[] | undefined) ?? [], why: String(a.why) });

  const project = join(dir, target);
  const own = new Map(programs.map((p) => [p.name, [] as string[]]));
  const shared: string[] = [];
  for (const f of filesUnder(project)) (own.get(f.slice(0, f.indexOf("/"))) ?? shared).push(f);
  const common = filesHash(project, shared, versions);
  return { hash: new Map([...own].map(([name, files]) => [name, filesHash(project, files, common)])), refusals, shared, own };
}

/** Which of `names` did not build, and what the build said. One that fails says nothing of the others. */
async function build(run: Run, target: string, project: string, names: string[]): Promise<Map<string, string[]>> {
  const failed = new Map<string, string[]>();
  const attempt = async (some: string[]): Promise<Ran> => {
    const ran = await capture([join(project, "bin/build"), ...some], BUILD_LIMIT, CXX_CACHE);
    run.times.add(target, "build", ran.cost);
    return ran;
  };
  if ((await attempt(names)).code === 0) return failed;
  for (const name of names) {
    const ran = await attempt([name]);
    if (ran.code !== 0) failed.set(name, ["does not build", ...lastLines(ran.err || ran.out, 25)]);
  }
  return failed;
}

/** Run one program's checks, a long one in shards; gives its output, or what went wrong. */
async function check(run: Run, target: string, project: string, p: Program, checks: number): Promise<{ out: string; problems: string[] }> {
  const last = run.lastTime(target, p.name);
  const n = shards(last, checks, run.slots, SHARD_SECONDS);
  // One that never ran may be the longest of all.
  const cost = last === undefined ? Number.POSITIVE_INFINITY : last / n;
  const parts = await Promise.all(
    Array.from({ length: n }, (_, i) =>
      run.pool.run(cost, async () => {
        const ran = await capture([join(project, "bin/test"), p.name, "--shard", `${i}/${n}`]);
        run.times.add(target, "run", ran.cost, p.name);
        return ran;
      }),
    ),
  );
  const out = parts.map((r) => r.out).join("");
  const silent = parts.find((r) => r.code === 124) ?? (sideChecks(out).size === 0 ? parts[0] : undefined);
  return { out, problems: silent === undefined ? [] : ["does not run", ...lastLines(silent.err || silent.out, 25)] };
}

/** Judge every program on one target. */
export async function judgeTarget(run: Run, target: string, programs: Program[], versions: string): Promise<Map<string, Side>> {
  const release = await lock(join(run.work, "locks", target), (pid) =>
    console.error(`${target}: waiting for the corpus run that builds it (process ${pid})`),
  );
  try {
    const printed = join(run.work, "printed", target);
    const project = join(run.work, "projects", target);
    const { hash, refusals, shared, own } = await print(run, target, programs, printed, versions);
    const kept = (p: Program) => join(run.work, "results", target, `${hash.get(p.name)}.jsonl`);
    const sides = new Map<string, Side>();
    const due: Program[] = [];
    for (const p of programs) {
      const code = p.refused.get(target);
      const refusal = refusals.get(p.name);
      if (code !== undefined) sides.set(p.name, { name: target, problems: refusalProblems(code, refusal), outcome: "refused" });
      else if (refusal !== undefined)
        sides.set(p.name, { name: target, problems: ["does not print", ...lastLines(refusal.why, 15)], outcome: "ran" });
      else if (!run.force && existsSync(kept(p))) {
        const problems = differences(await run.engine(p), sideChecks(readFileSync(kept(p), "utf8")), target);
        sides.set(p.name, { name: target, problems, outcome: "known" });
      } else due.push(p);
    }
    if (due.length === 0) return sides;

    sync(join(printed, target), [...shared, ...due.flatMap((p) => own.get(p.name) ?? [])], project);
    const broken = await build(
      run,
      target,
      project,
      due.map((p) => p.name),
    );
    await Promise.all(
      due.map(async (p) => {
        const side = (problems: string[]) => sides.set(p.name, { name: target, problems, outcome: "ran" });
        const unbuilt = broken.get(p.name);
        if (unbuilt !== undefined) return side(unbuilt);
        const engine = await run.engine(p);
        const { out, problems } = await check(run, target, project, p, engine.size);
        if (problems.length > 0) return side(problems);
        const answered = sideChecks(out);
        // A runner that died half way has answered nothing worth remembering.
        if ([...engine.keys()].every((name) => answered.has(name))) keep(kept(p), out);
        return side(differences(engine, answered, target));
      }),
    );
    return sides;
  } finally {
    release();
  }
}
