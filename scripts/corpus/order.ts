// The order in which an app writes its store and answers. No kill shows it, for what the system was given is there after one:
// it is what a power cut leaves. `strace` says each call that writes, flushes and renames.
import { readdirSync, readFileSync } from "node:fs";
import { basename, dirname } from "node:path";
import { type Kills, Shell, type Spoken, STRACE } from "./kills.ts";
import type { Runs } from "./runs.ts";

const TRACED = "write,pwrite64,writev,fsync,fdatasync,rename,renameat,renameat2";

/** Turns that write the store, each whole, and lines on standard output only behind one of them. */
const RIGHT = /^(?:w+frd)(?:s|w+frd)*$/;

/**
 * A letter for each call on the store and for each line that is said: `w`rites the new file, `f`lushes it, `r`enames it over
 * the store, flushes the fol`d`er, `s`ays something. Only of who renamed: an app may be started by a script.
 */
export function orderOf(trace: string, store: string): string {
  const [folder, name] = [basename(dirname(store)), basename(store)];
  const calls = trace.split("\n").map((line): [string, string] => {
    const [, who = "", what = ""] = /^(\d+) +(.*)$/.exec(line) ?? [];
    const isNew = new RegExp(`^\\w+\\(\\d+<[^>]*/${RegExp.escape(name)}\\.\\d+\\.tmp>`).test(what);
    if (/^p?write/.test(what)) return [who, isNew ? "w" : what.replace(/^\w+/, "").startsWith("(1<") ? "s" : ""];
    if (/^rename/.test(what)) return [who, what.includes(`"${name}"`) || what.includes(`/${name}"`) ? "r" : ""];
    if (/^f(data)?sync/.test(what)) return [who, isNew ? "f" : what.includes(`/${folder}>`) ? "d" : ""];
    return [who, ""];
  });
  const writers = new Set(calls.flatMap(([who, letter]) => (letter === "r" ? [who] : [])));
  return calls.map(([who, letter]) => (writers.has(who) ? letter : "")).join("");
}

/** The first call of `kills.txt`, by each app. */
export async function playOrder(kills: Kills, executables: string[], runs: Runs): Promise<string[]> {
  const [first] = kills.calls as [Spoken];
  const wrong: string[] = [];
  let turn = 0;
  const shell = new Shell(executables, runs, () => turn, kills);
  const trace = `${shell.store}.trace`;
  const under = [...STRACE, "--decode-fds=path", `--output=${trace}`, `--trace=${TRACED}`];
  try {
    for (; turn < executables.length; turn++) {
      const { code, err } = await shell.call(first.args, undefined, under);
      const order = orderOf(readFileSync(trace, "utf8"), shell.store);
      if (code !== 0) wrong.push(`${executables[turn]} under strace ends with ${code}: ${err}`);
      else if (!RIGHT.test(order)) wrong.push(`${executables[turn]} writes its store in another order: ${order}, not ${RIGHT.source}`);
    }
    return wrong;
  } finally {
    await shell.close();
  }
}

/** What fails under `strace`, and whether the call is done all the same. */
const FAILURES: readonly (readonly [what: string, inject: readonly string[], isDone: boolean])[] = [
  ["no file is left to open the folder", ["--trace-path=.", "--trace=openat", "--inject=openat:error=EMFILE"], false],
  ["the new store is not flushed", ["--trace=fsync", "--inject=fsync:error=EIO:when=1"], false],
  // It is there for everybody by then: whoever is told that it is not does it twice.
  ["the folder is not flushed", ["--trace=fsync", "--inject=fsync:error=EIO:when=2"], true],
];

/** The first call of `kills.txt` by each app while something fails: it is done and says so, or neither, and leaves nothing. */
export async function playFailures(kills: Kills, executables: string[], runs: Runs): Promise<string[]> {
  const [first] = kills.calls as [Spoken];
  const wrong: string[] = [];
  let turn = 0;
  const shell = new Shell(executables, runs, () => turn, kills);
  try {
    for (; turn < executables.length; turn++)
      for (const [what, inject, isDone] of FAILURES) {
        const before = shell.file();
        const { code } = await shell.call(first.args, undefined, [...STRACE, "--output=/dev/null", ...inject]);
        const left = readdirSync(dirname(shell.store)).filter((name) => name.endsWith(".tmp"));
        const [says, is] = [code === 0, shell.file() !== before];
        if (says !== isDone || is !== isDone || left.length > 0)
          wrong.push(
            `${executables[turn]}, ${what}: it ends with ${code}, the store is ${is ? "new" : "as it was"}, left are ${JSON.stringify(left)}`,
          );
      }
    return wrong;
  } finally {
    await shell.close();
  }
}
