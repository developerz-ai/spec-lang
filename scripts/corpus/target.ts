// One target's side of the judge: print every program as one batch project, build the ones whose result is not known
// yet, run their checks.
//
// What a printed program reports is a function of its files, of what the batch shares and of the target's toolchain,
// so a result is kept under the hash of the three and an unchanged program is not built again.
import { existsSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { join } from "node:path";
import { lock } from "../lib/lock.ts";
import { filesHash, filesUnder, keep, sync } from "./files.ts";
import { type Checks, compared, differences, errorLines, lastLines, objects, type Refusal, refusalProblems, sideChecks } from "./judge.ts";
import { engineOf, playKills } from "./kills.ts";
import { type Pool, shards } from "./pool.ts";
import { APP_LIMITS, BUILD_LIMITS, capture, type Ran } from "./process.ts";
import type { Program } from "./programs.ts";
import { playAll, type Runs } from "./runs.ts";
import { type Complaints, READERS, readerKey } from "./strict.ts";
import type { Times } from "./times.ts";

/** Every printer, with the commands whose versions decide what its output does. */
export const TARGETS: Record<string, string[][]> = {
  rust: [["rustc", "-vV"]],
  ts: [["bun", "--revision"]],
  ruby: [["ruby", "-v"]],
  cpp: [
    ["c++", "--version"],
    ["cmake", "--version"],
    ["clang-format", "--version"],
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

/** What the sanitizers of C++ end a run with. A check that fails ends it with 1. */
const CAUGHT = 86;

/** C++ that reads what is gone may still answer rightly, by luck: built and run with these, it ends there. */
const SANITIZED = {
  // GCC takes what the sanitizers add for a read of what nobody has set.
  build: { CXXFLAGS: "-fsanitize=address,undefined -fno-sanitize-recover=all -g1 -Wno-maybe-uninitialized" },
  run: {
    ASAN_OPTIONS: `detect_stack_use_after_return=1:detect_leaks=0:exitcode=${CAUGHT}`,
    UBSAN_OPTIONS: `exitcode=${CAUGHT}`,
  },
};

/** What a sanitizer found, and the calls that led there, without the picture of the memory around it. */
export const caught = (err: string): string[] =>
  err
    .split("\n")
    .filter((l) => /runtime error: |ERROR: \w+Sanitizer: |^\s*#\d+ .*\/(src|include|tests)\/(?!libsanitizer)/.test(l))
    .slice(0, 12);

/** What the build of a target finds in its environment. */
const buildEnv = ({ sanitized }: Run): Record<string, string> => {
  if (!sanitized) return CXX_CACHE;
  return { ...CXX_CACHE, CXXFLAGS: [CXX_CACHE.CXXFLAGS ?? "", SANITIZED.build.CXXFLAGS].join(" ").trim() };
};

/**
 * What one side says of one program: empty `problems` is agreement. `unjudged`: the machine was too busy to say. `compared`: how
 * many checks ran here and on the engine, where it came to that.
 */
export type Side = { name: string; problems: string[]; outcome: "ran" | "known" | "refused" | "unjudged"; compared?: number };

/** A side of which nothing is known, because the clock ended a command it stands on. */
export const unjudged = (name: string, said: string[]): Side => ({ name, problems: ["not judged", ...said], outcome: "unjudged" });

/** What the engine says of a program; undefined when the machine was too busy to hear it. */
export type Engine = Checks | undefined;

export type Run = {
  spec: string;
  work: string;
  force: boolean;
  pool: Pool;
  slots: number;
  times: Times;
  /** Whether a linter's warnings count too: what is made from a seed is odd, and a printed gate ends at errors alone. */
  warnings: boolean;
  /** Whether C++ is built with its sanitizers. One folder of `work` is always one or the other. */
  sanitized: boolean;
  /** How much a check draws, as options that `spec-lang test` and every printed runner take; none for the defaults. */
  counts: string[];
  /** CPU seconds a program's checks took on a side when they last ran. */
  lastTime: (side: string, program: string) => number | undefined;
  engine: (p: Program) => Promise<Engine>;
};

/** A side that answered, put to the engine. */
export const against = (engine: Engine, answered: Checks, name: string, outcome: "ran" | "known"): Side =>
  engine === undefined
    ? unjudged(name, ["the engine is not judged, and nothing else says what is right"])
    : { name, problems: differences(engine, answered, name), outcome, compared: compared(engine, answered) };

/** A shard of a long program takes about this long (CPU seconds). */
const SHARD_SECONDS = 3;

/** What the commands of a toolchain say of their versions; it throws when one does not run. */
export async function versionsOf(commands: string[][]): Promise<string> {
  const versions = await Promise.all(commands.map(async (command) => ({ command, ran: await capture(command) })));
  for (const { command, ran } of versions) if (ran.code !== 0) throw new Error(`\`${command.join(" ")}\` does not run`);
  return versions.map((v) => v.ran.out).join("\n");
}

type Printed = { hash: Map<string, string>; refusals: Map<string, Refusal>; shared: string[]; own: Map<string, string[]> };

async function print(run: Run, target: string, programs: Program[], dir: string, versions: string): Promise<Printed> {
  rmSync(dir, { recursive: true, force: true });
  const named = programs.map((p) => `${p.name}=${p.path}`);
  const ran = await capture([run.spec, "build", "--batch", ...named, "--target", target, "--out", dir], BUILD_LIMITS);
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
  const common = filesHash(project, shared, versions + readerKey(target));
  return { hash: new Map([...own].map(([name, files]) => [name, filesHash(project, files, common)])), refusals, shared, own };
}

/** What a build that failed said. A compiler writes to one stream, and what started it to the other. */
const saidOf = ({ out, err }: Ran): string[] => [out, err].flatMap((text) => (text.trim() === "" ? [] : errorLines(text, 25)));

/** What became of the names that did not build. One that fails says nothing of the others. */
async function build(run: Run, target: string, project: string, names: string[]): Promise<Map<string, Side>> {
  const failed = new Map<string, Side>();
  const attempt = async (some: string[]): Promise<Ran> => {
    const ran = await capture([join(project, "bin/build"), ...some], BUILD_LIMITS, buildEnv(run));
    run.times.add(target, "build", ran.cost);
    return ran;
  };
  if ((await attempt(names)).code === 0) return failed;
  for (const name of names) {
    const ran = await attempt([name]);
    if (ran.code === 0) continue;
    const said = saidOf(ran);
    const side: Side = { name: target, problems: ["does not build", ...said], outcome: "ran" };
    failed.set(name, ran.ended === "clock" ? unjudged(target, said) : side);
  }
  return failed;
}

/** What a strict reader of the language says of those of `names` that built, beside what the build said. */
async function read(run: Run, target: string, project: string, programs: Program[], broken: Map<string, Side>): Promise<void> {
  const reader = READERS[target];
  if (reader === undefined) return;
  const built = programs.filter((p) => !broken.has(p.name));
  let late: Ran | undefined;
  const ask = (command: string[], cwd: string): Promise<Ran> =>
    run.pool.run(Number.POSITIVE_INFINITY, async () => {
      const ran = await capture(command, BUILD_LIMITS, {}, cwd);
      run.times.add(target, "build", ran.cost);
      if (ran.ended === "clock") late = ran;
      return ran;
    });
  // A tool that the busy machine stopped has said nothing, whatever the reader made of that.
  const said = await reader({ project, programs: built, spec: run.spec, warnings: run.warnings }, ask).catch((e: unknown): Complaints => {
    if (late === undefined) throw e;
    return new Map();
  });
  if (late !== undefined) for (const { name } of built) broken.set(name, unjudged(target, lastLines(late.err, 5)));
  else
    for (const [name, lines] of said)
      broken.set(name, { name: target, problems: ["is not taken by a strict reader", ...lines], outcome: "ran" });
}

/** Run one program's checks, a long one in shards; gives its output, or the side of one that did not answer. */
async function check(run: Run, target: string, project: string, p: Program, checks: number): Promise<string | Side> {
  const last = run.lastTime(target, p.name);
  const n = shards(last, checks, run.slots, SHARD_SECONDS);
  // One that never ran may be the longest of all.
  const cost = last === undefined ? Number.POSITIVE_INFINITY : last / n;
  const parts = await Promise.all(
    Array.from({ length: n }, (_, i) =>
      run.pool.run(cost, async () => {
        const command = [join(project, "bin/test"), p.name, "--shard", `${i}/${n}`, ...run.counts];
        const ran = await capture(command, undefined, run.sanitized ? SANITIZED.run : {});
        run.times.add(target, "run", ran.cost, p.name);
        return ran;
      }),
    ),
  );
  const out = parts.map((r) => r.out).join("");
  const stopped = parts.filter((r) => r.ended !== undefined || r.code === CAUGHT);
  // One that gives no answer says more than another that the busy machine stopped.
  const silent = stopped.find((r) => r.ended !== "clock") ?? stopped[0] ?? (sideChecks(out).size === 0 ? parts[0] : undefined);
  if (silent === undefined) return out;
  const said = silent.code === CAUGHT ? caught(silent.err) : lastLines(silent.err || silent.out, 25);
  return silent.ended === "clock" ? unjudged(target, said) : { name: target, problems: ["does not run", ...said], outcome: "ran" };
}

/** Where a printed app's `bin/build` puts its executable. */
const EXECUTABLES: Record<string, string> = { rust: "target/release", ts: "dist", ruby: "exe", cpp: "build" };

/** How an app is built, played and judged, all of this directory: a verdict that another judge gave is asked for again. */
export const JUDGE = readdirSync(import.meta.dir)
  .filter((f) => f.endsWith(".ts") && !f.endsWith(".test.ts"))
  .sort()
  .map((f) => readFileSync(join(import.meta.dir, f), "utf8"));

/** Where a target's printed app of a program is, and where it is built. */
export const appOf = (run: Run, target: string, p: Program): { printed: string; built: string } => ({
  printed: join(run.work, "printed-apps", target, p.name),
  built: join(run.work, "apps", target, p.name),
});

/** Prints the program's app; gives the hash of its files and of what it must do. One to be refused is. */
export async function printApp(run: Run, target: string, p: Program, runs: Runs): Promise<string> {
  const dir = appOf(run, target, p).printed;
  rmSync(dir, { recursive: true, force: true });
  const ran = await capture([run.spec, "build", p.path, "--app", runs.apps.get(target) ?? "", "--out", dir], BUILD_LIMITS);
  run.times.add(target, "print", ran.cost);
  const code = runs.refused.get(target);
  if (code !== undefined) {
    const codes = [...ran.err.matchAll(/^error\[([A-Z-]+)\]/gm)].map((m) => m[1]);
    if (ran.code !== 0 && codes.length > 0 && codes.every((c) => c === code)) return ` refused ${code}`;
    throw new Error(`${target}: the app of ${p.name} is not refused with ${code}\n${lastLines(ran.err, 15).join("\n")}`);
  }
  if (ran.code !== 0) throw new Error(`${target}: the app of ${p.name} is not printed\n${lastLines(ran.err, 15).join("\n")}`);
  return filesHash(
    dir,
    filesUnder(dir),
    JSON.stringify([runs, p.kills, JUDGE], (_, v) => (v instanceof Map ? [...v] : v)),
  );
}

/** Brings the printed app to where it is built: what has not changed is not built again. */
export function placeApp(run: Run, target: string, p: Program): void {
  const { printed, built } = appOf(run, target, p);
  sync(printed, filesUnder(printed), built);
}

/** Builds the app that is in its place; gives its executable, or the side of one that has none. */
export async function buildApp(run: Run, target: string, p: Program, runs: Runs): Promise<string | Side> {
  const { built } = appOf(run, target, p);
  const ran = await capture([join(built, "bin/build")], BUILD_LIMITS, buildEnv(run));
  run.times.add(target, "build", ran.cost);
  const said = saidOf(ran);
  if (ran.ended === "clock") return unjudged(target, said);
  if (ran.code !== 0) return { name: target, problems: ["its app does not build", ...said], outcome: "ran" };
  // Its own check denies them.
  if (/\bwarning\b.*:/.test(ran.err)) return { name: target, problems: ["its app builds with warnings", ...said], outcome: "ran" };
  return join(built, EXECUTABLES[target] ?? "", runs.bin);
}

/** Builds the printed app and plays its cases; gives what is wrong, or the side of one that did not get to them. */
async function playApp(run: Run, target: string, p: Program, runs: Runs): Promise<string[] | Side> {
  const executable = await buildApp(run, target, p, runs);
  if (typeof executable !== "string") return executable;
  let late: Ran | undefined;
  const wrong = await playAll(runs, async (args, cwd, env, dies) => {
    const ran = await capture([executable, ...args], APP_LIMITS, env, cwd, dies);
    run.times.add(target, "run", ran.cost);
    if (ran.ended === "clock") late = ran;
    return ran;
  });
  if (late !== undefined) return unjudged(target, lastLines(late.err, 5));
  return p.kills === undefined ? wrong : [...wrong, ...(await playKills(p.kills, [executable], runs, engineOf(run.spec, p.path)))];
}

/** Nobody else prints or builds this target until the lock is let go. */
export const alone = (run: Run, target: string): Promise<() => void> =>
  lock(join(run.work, "locks", target), (pid) => console.error(`${target}: waiting for the corpus run that builds it (process ${pid})`));

/** Judge every program on one target. */
export async function judgeTarget(run: Run, target: string, programs: Program[], versions: string): Promise<Map<string, Side>> {
  const release = await alone(run, target);
  try {
    const printed = join(run.work, "printed", target);
    const project = join(run.work, "projects", target);
    const { hash, refusals, shared, own } = await print(run, target, programs, printed, versions);
    const apps = new Map<string, string>();
    for (const p of programs) {
      if (p.runs === undefined || !hash.has(p.name) || p.refused.has(target)) continue;
      apps.set(p.name, await printApp(run, target, p, p.runs));
    }
    const kept = (p: Program) => join(run.work, "results", target, `${hash.get(p.name)}${apps.get(p.name) ?? ""}.jsonl`);
    const sides = new Map<string, Side>();
    const due: Program[] = [];
    for (const p of programs) {
      const code = p.refused.get(target);
      const refusal = refusals.get(p.name);
      if (code !== undefined) sides.set(p.name, { name: target, problems: refusalProblems(code, refusal), outcome: "refused" });
      else if (refusal !== undefined)
        sides.set(p.name, { name: target, problems: ["does not print", ...lastLines(refusal.why, 15)], outcome: "ran" });
      else if (!run.force && existsSync(kept(p))) {
        sides.set(p.name, against(await run.engine(p), sideChecks(readFileSync(kept(p), "utf8")), target, "known"));
      } else due.push(p);
    }
    if (due.length === 0) return sides;

    sync(join(printed, target), [...shared, ...due.flatMap((p) => own.get(p.name) ?? [])], project);
    const taken = due.filter((p) => p.runs !== undefined && !p.runs.refused.has(target));
    const appDir = join(run.work, "apps", target);
    for (const p of taken) placeApp(run, target, p);
    const app = (p: Program): Promise<string[] | Side> => {
      const { runs } = p;
      if (runs === undefined || !taken.includes(p)) return Promise.resolve([]);
      return run.pool.run(Number.POSITIVE_INFINITY, () => playApp(run, target, p, runs));
    };
    const names = due.map((p) => p.name);
    const broken = await build(run, target, project, names);
    await read(run, target, project, due, broken);
    // An app also has the runtimes of its libraries, which no check meets.
    await read(run, target, appDir, taken, broken);
    await Promise.all(
      due.map(async (p) => {
        const unbuilt = broken.get(p.name);
        if (unbuilt !== undefined) return sides.set(p.name, unbuilt);
        const engine = await run.engine(p);
        const out = await check(run, target, project, p, engine?.size ?? 1);
        if (typeof out !== "string") return sides.set(p.name, out);
        const answered = sideChecks(out);
        const wrong = await app(p);
        if (!Array.isArray(wrong)) return sides.set(p.name, wrong);
        // A runner that died half way has answered nothing worth remembering, and only the engine knows how far it got.
        // What an app did wrong is not in the answer that is kept.
        if (engine !== undefined && wrong.length === 0 && [...engine.keys()].every((name) => answered.has(name))) keep(kept(p), out);
        const side = against(engine, answered, target, "ran");
        return sides.set(p.name, { ...side, problems: [...side.problems, ...wrong] });
      }),
    );
    return sides;
  } finally {
    release();
  }
}
