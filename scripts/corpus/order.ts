// The order in which an app writes its store and answers. No kill shows it, for what the system was given is there after one:
// it is what a power cut leaves. `strace` says each call that writes, flushes and renames.
import { readdirSync, readFileSync } from "node:fs";
import { basename, dirname } from "node:path";
import { type Kills, Shell, type Spoken, STRACE } from "./kills.ts";
import type { Runs } from "./runs.ts";

const TRACED = "write,pwrite64,writev,pwritev,pwritev2,fsync,fdatasync,rename,renameat,renameat2";

/** Turns that write the store, each whole, and lines on standard output only behind one of them. */
const RIGHT = /^(?:w+frd)+(?:s|w+frd)*$/;
/** `said`: how many lines there are of the call in the end. A trace that has none of them has not seen who said them. */
export const isRight = (order: string, said: number): boolean => RIGHT.test(order) && order.includes("s") === said > 0;

/** What a call does to the store, or that it says something: a letter of `orderOf`, or nothing that is asked about. */
function letterOf(call: string, store: string, output: string): string {
  const [, name = "", path = ""] = /^(\w+)\((?:\d+<([^>]*)>)?/.exec(call) ?? [];
  const isNew = path.startsWith(`${store}.`) && /^\.\d+\.tmp$/.test(path.slice(store.length));
  if (/write/.test(name)) return isNew ? "w" : path === output ? "s" : "";
  if (/^rename/.test(name)) return call.includes(`"${basename(store)}"`) || call.includes(`/${basename(store)}"`) ? "r" : "";
  if (/sync$/.test(name)) return isNew ? "f" : path === dirname(store) ? "d" : "";
  return "";
}

/**
 * A letter for each call on the store and for each line that is said: `w`rites the new file, `f`lushes it, `r`enames it over
 * the store, flushes the fol`d`er, `s`ays something: writes to `output`, which is what the app has for its standard output,
 * whichever of its processes does it. A capital for one that did not succeed. What is said may be read from when it begins;
 * every other call counts once it is over, for somebody else may do something meanwhile.
 */
export function orderOf(trace: string, store: string, output: string): string {
  /** Of each thread the call that is not over. */
  const begun = new Map<string, string>();
  let order = "";
  for (const line of trace.split("\n")) {
    const [, who = "", what = ""] = /^(\d+) +(.*)$/.exec(line) ?? [];
    const goesOn = what.startsWith("<... ");
    const letter = letterOf(goesOn ? (begun.get(who) ?? "") : what, store, output);
    if (letter === "s" && !goesOn) order += letter;
    if (what.endsWith("<unfinished ...>")) begun.set(who, what);
    else if (!/\) += \d+[^=]*$/.test(what)) order += letter.toUpperCase();
    else if (letter !== "s") order += letter;
  }
  return order;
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
      const { code, err, said } = await shell.call(first.args, undefined, under);
      const order = orderOf(readFileSync(trace, "utf8"), shell.store, shell.log);
      if (code !== 0) wrong.push(`${executables[turn]} under strace ends with ${code}: ${err}`);
      else if (!isRight(order, said.length))
        wrong.push(`${executables[turn]} writes its store in another order: ${order} with ${said.length} lines said, not ${RIGHT.source}`);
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
