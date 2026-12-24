// The apps of every language on one store: each goes on where another was killed (README.md: an app that is killed).
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { takeFile } from "../lib/flock.ts";
import { playEveryKill } from "./every-kill.ts";
import { keep } from "./files.ts";
import { asked, engineOf, type Kills, playKills, Shell, type Spoken, type World, worldOf } from "./kills.ts";
import type { Program } from "./programs.ts";
import type { Runs } from "./runs.ts";
import { alone, buildApp, placeApp, printApp, type Run, type Side, TARGETS } from "./target.ts";

/** What `--target` calls it. */
export const MIXED = "mixed";
/** The commands whose versions decide what it says. */
export const MIXED_TOOLS = [...Object.values(TARGETS).flat(), ["strace", "--version"], ["flock", "--version"]];

/** How they are played: another way of it is asked again. */
const JUDGE = ["mixed.ts", "kills.ts", "every-kill.ts"].map((file) => readFileSync(join(import.meta.dir, file), "utf8")).join("");

/** The languages that build an app of the program. */
const languages = (p: Program, runs: Runs): string[] =>
  Object.keys(TARGETS).filter((t) => !p.refused.has(t) && !runs.refused.has(t) && runs.apps.has(t));

/** Judges every program that has a `kills.txt`. */
export async function judgeMixed(run: Run, programs: Program[], versions: string): Promise<Map<string, Side>> {
  const sides = new Map<string, Side>();
  const played = programs.flatMap((p) => (p.runs && p.kills ? [{ p, runs: p.runs, kills: p.kills }] : []));
  if (played.length === 0) return sides;
  // In one order everywhere, and the judge of one language holds only that one.
  const held: (() => void)[] = [];
  for (const target of Object.keys(TARGETS)) held.push(await alone(run, target));
  try {
    for (const one of played) sides.set(one.p.name, await judge(run, one, versions));
    return sides;
  } finally {
    for (const release of held) release();
  }
}

/** Who only reads does not wait for another who does: each app answers a question while the store's lock is held so. */
async function playReaders(kills: Kills, executables: string[], runs: Runs): Promise<string[]> {
  const wrong: string[] = [];
  let turn = 0;
  const shell = new Shell(executables, runs, () => turn);
  const [first, ask] = [kills.calls[0], kills.asks[0]] as [Spoken, Spoken];
  const lock = `${shell.store}.lock`;
  try {
    await shell.call(first.args);
    const reader = Bun.spawn(["flock", "--shared", lock, "sleep", "60"]);
    // It has the lock once nobody gets it alone.
    for (let mine = takeFile(lock); mine; mine = takeFile(lock)) {
      mine();
      await Bun.sleep(10);
    }
    for (; turn < executables.length; turn++) {
      const { code, err } = await shell.call(ask.args);
      if (code !== 0) wrong.push(`${executables[turn]} waits for another reader: it ends with ${code}: ${err}`);
    }
    if (reader.exitCode !== null) wrong.push("the other reader was gone before all had answered");
    reader.kill("SIGKILL");
    await reader.exited;
    return wrong;
  } finally {
    await shell.close();
  }
}

/** Who stays waits for the place of another who does, and ends when it is asked to meanwhile. */
async function playSeconds(kills: Kills, executables: string[], runs: Runs): Promise<string[]> {
  const wrong: string[] = [];
  let turn = 0;
  const shell = new Shell(executables, runs, () => turn, kills);
  const release = takeFile(shell.place);
  try {
    for (; turn < executables.length; turn++) {
      await shell.serve();
      if (!(await shell.tries())) wrong.push(`${executables[turn]} serve does not try for its place`);
      const ended = await shell.end("SIGTERM");
      if (ended !== 0) wrong.push(`${executables[turn]} serve waits for its place, and ends with ${ended} when it is asked to`);
    }
    return wrong;
  } finally {
    release?.();
    await shell.close();
  }
}

/**
 * A server that is asked to end while its calls to the outside are out waits for them, and makes no more: the next goes on
 * with what is left, and asks nothing again.
 */
async function playEnds(kills: Kills, executables: string[], runs: Runs, world: World): Promise<string[]> {
  const request = kills.calls.find((call) => call.isRequest);
  if (request === undefined) return [];
  const wrong: string[] = [];
  let turn = 0;
  const shell = new Shell(executables, runs, () => turn, kills);
  try {
    for (; turn < executables.length; turn++) {
      const which = `${executables[turn]} ${kills.serve.join(" ")}`;
      await shell.serve();
      const { code, err } = await shell.request(request.args);
      if (code !== 0) wrong.push(`${which}: ${JSON.stringify(request.args)} is answered with ${err}`);
      const ended = await shell.end("SIGTERM");
      if (ended !== 0) wrong.push(`${which} ends with ${ended} when it is asked to while calls are out`);
      if (shell.open() !== 0) wrong.push(`${which} ends before ${shell.open()} of its calls are answered`);
    }
    const is = await worldOf(kills, shell, [await asked(kills, world, Array(executables.length).fill(request.says))]);
    if (Array.isArray(is)) wrong.push(`after servers that ended while calls were out, the app says ${JSON.stringify(is)}`);
    const twice = shell.twice(kills.attempts);
    return twice === undefined ? wrong : [...wrong, `the outside is asked twice, and nobody was killed: ${twice}`];
  } finally {
    await shell.close();
  }
}

async function judge(run: Run, { p, runs, kills }: { p: Program; runs: Runs; kills: Kills }, versions: string): Promise<Side> {
  const targets = languages(p, runs);
  const hash = new Bun.CryptoHasher("sha256").update(versions).update(JUDGE);
  for (const t of targets) hash.update(await printApp(run, t, p, runs));
  const kept = join(run.work, "results", MIXED, `${hash.digest("hex")}.txt`);
  if (!run.force && existsSync(kept)) return { name: MIXED, problems: [], outcome: "known" };
  const executables: string[] = [];
  for (const t of targets) {
    placeApp(run, t, p);
    const built = await buildApp(run, t, p, runs);
    if (typeof built !== "string") return { ...built, name: MIXED };
    executables.push(built);
  }
  const world = engineOf(run.spec, p.path);
  const played = [
    playKills(kills, executables, runs, world, 2),
    playEveryKill(kills, executables, runs, world),
    playReaders(kills, executables, runs),
    playSeconds(kills, executables, runs),
    playEnds(kills, executables, runs, world),
  ];
  const problems = (await Promise.all(played)).flat();
  if (problems.length === 0) keep(kept, "");
  return { name: MIXED, problems, outcome: "ran" };
}
