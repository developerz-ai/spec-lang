// An app killed before each of its writes in turn: no moment is left to chance (README.md: an app that is killed).
// `strace` counts the system calls that change something and ends the process as it comes to one of them.
import { readFileSync, writeFileSync } from "node:fs";
import { answers, asked, heard, type Kills, Shell, type Spoken, type World } from "./kills.ts";
import type { Runs } from "./runs.ts";

/** What changes a file or tells somebody something. `strace` counts the calls of each by itself. */
const WRITES = ["write", "pwrite64", "writev", "rename", "renameat", "renameat2", "unlink", "unlinkat", "fsync", "fdatasync", "flock"];
/** More of one than any call makes: an app that never comes to its end is told so. */
const MOST = 2_000;
/** What the first call makes wait is due then, and more than one thing with it. */
const LATER_MS = 60_000;

const killedAt = (write: string, n: number): string[] => [
  "strace",
  "--follow-forks",
  "--quiet=all",
  "--output=/dev/null",
  `--trace=${write}`,
  `--inject=${write}:signal=SIGKILL:when=${n}`,
];

/**
 * The first call of `kills.txt` is made, a minute passes, and it is made again: that does what fell due, answers and says
 * lines. Each app is killed in it before its first `write`, its second, and so on, then before each `rename` and each of
 * the others; then another goes on. What is not as in
 * the engine's world, a line each.
 */
export async function playEveryKill(
  kills: Kills,
  executables: string[],
  app: Pick<Runs, "bin" | "store">,
  world: World,
): Promise<string[]> {
  const [first] = kills.calls as [Spoken];
  const before = [first.says, `clock.advance(${LATER_MS}ms)`];
  const [without, done] = await Promise.all([asked(kills, world, before), asked(kills, world, [...before, first.says])]);
  const one = async (which: number): Promise<string[]> => {
    let turn = which;
    // The one that is killed, then the others in turn.
    const shell = new Shell(executables, app, () => turn++);
    try {
      const began = await shell.call(first.args);
      if (began.code !== 0) return [`${JSON.stringify(first.args)} ends with ${began.code}: ${began.err}`];
      const store = readFileSync(shell.store);
      shell.pass(LATER_MS);
      /** Kills it there; what is wrong, or whether it was killed at all. */
      const kill = async (write: string, n: number): Promise<string | boolean> => {
        writeFileSync(shell.store, store);
        const said = shell.lines().length;
        turn = which;
        const { code, err } = await shell.call(first.args, undefined, killedAt(write, n));
        if (code !== null && code !== 0) return `under strace it ends with ${code}: ${err}`;
        const told = [];
        for (const a of kills.asks) told.push(await shell.call(a.args));
        const due = shell.lines().slice(said);
        const is = answers(kills, done, told) ? done : code === null && answers(kills, without, told) ? without : undefined;
        if (is === undefined) return `the app says ${JSON.stringify(told.map((t) => t.said))}`;
        const isKilled = code === null;
        const lines = due.filter((line) => kills.due?.test(line));
        return heard(lines, is.fell, isKilled ? 1 : 0) ?? isKilled;
      };
      for (const write of WRITES)
        for (let n = 1; ; n++) {
          const was = n > MOST ? "it makes no end of them" : await kill(write, n);
          if (typeof was === "string") return [`${executables[which]}, killed before its ${write} ${n}: ${was}`];
          if (!was) break;
        }
      return [];
    } finally {
      await shell.close();
    }
  };
  const wrong = await Promise.all(executables.map((_, i) => one(i)));
  return wrong.flat();
}
