// The order in which an app writes its store and answers. No kill shows it, for what the system was given is there after one:
// it is what a power cut leaves. `strace` says each call that writes, flushes and renames.
import { readdirSync, readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { type Kills, Shell, type Spoken, STRACE } from "./kills.ts";
import type { Runs } from "./runs.ts";

const TRACED = "write,pwrite64,writev,pwritev,pwritev2,fsync,fdatasync,rename,renameat,renameat2";

/** Turns that write the store, each whole, and lines on standard output only behind one of them. */
const RIGHT = /^(?:w+frd)+(?:s|w+frd)*$/;
/** `said`: how many lines there are of the call in the end. A trace that has none of them has not seen who said them. */
export const isRight = (order: string, said: number): boolean => RIGHT.test(order) && order.includes("s") === said > 0;

/** What a call is about: a letter of `orderOf`, or none that is asked about, and the new file, where it writes, flushes or renames one. */
type Called = { letter: string; file?: string };

/** The paths of a call, as the system finds them: from the folder that stands before one, or from that of the store, where the app runs. */
const pathsIn = (call: string, store: string): string[] =>
  [...call.matchAll(/(?:<([^>]*)>, )?"([^"]*)"/g)].map(([, from, path = ""]) => resolve(from ?? dirname(store), path));

function calledOf(call: string, store: string, output: string): Called {
  const [, name = "", path = ""] = /^(\w+)\((?:\d+<([^>]*)>)?/.exec(call) ?? [];
  const isNew = path.startsWith(`${store}.`) && /^\.\d+\.tmp$/.test(path.slice(store.length));
  if (/write/.test(name)) return isNew ? { letter: "w", file: path } : { letter: path === output ? "s" : "" };
  if (/^rename/.test(name)) {
    const [from, to] = pathsIn(call, store);
    return to === store ? { letter: "r", file: from } : { letter: "" };
  }
  if (/sync$/.test(name)) return isNew ? { letter: "f", file: path } : { letter: path === dirname(store) ? "d" : "" };
  return { letter: "" };
}

/**
 * A letter for each call on the store and for each line that is said: `w`rites the new file, `f`lushes it, `r`enames it over
 * the store, flushes the fol`d`er, `s`ays something: writes to `output`, which is what the app has for its standard output,
 * whichever of its processes does it. A capital for one that did not succeed, and a `?` for one that flushes or renames
 * another file than the one written last. What is said may be read from when it begins; every other call counts once it is
 * over, for somebody else may do something meanwhile.
 */
export function orderOf(trace: string, store: string, output: string): string {
  /** Of each thread the call that is not over. */
  const begun = new Map<string, string>();
  let written: string | undefined;
  let order = "";
  for (const line of trace.split("\n")) {
    const [, who = "", what = ""] = /^(\d+) +(.*)$/.exec(line) ?? [];
    const goesOn = what.startsWith("<... ");
    const { letter, file } = calledOf(goesOn ? (begun.get(who) ?? "") : what, store, output);
    if (letter === "s" && !goesOn) order += letter;
    if (what.endsWith("<unfinished ...>")) {
      begun.set(who, what);
      continue;
    }
    if (letter === "w") written = file;
    if (!/\) += \d+[^=]*$/.test(what)) order += letter.toUpperCase();
    else if (letter !== "s") order += file === written || file === undefined ? letter : "?";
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
/** What an app ends with that could not write its store (libs/cli/real/README.md). One that hung or was killed has not said so. */
const UNWRITABLE = 3;

/** Whether the call ended as it has to: done, and it says so, or neither, and nothing is left beside the store. */
export const isHonest = ({ code, isNew, left }: { code: number | null; isNew: boolean; left: string[] }, isDone: boolean): boolean =>
  code === (isDone ? 0 : UNWRITABLE) && isNew === isDone && left.length === 0;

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
        const isNew = shell.file() !== before;
        if (!isHonest({ code, isNew, left }, isDone))
          wrong.push(
            `${executables[turn]}, ${what}: it ends with ${code}, the store is ${isNew ? "new" : "as it was"}, left are ${JSON.stringify(left)}`,
          );
      }
    return wrong;
  } finally {
    await shell.close();
  }
}
