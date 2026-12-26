// How much a leg asked, by its log, held against what is written down of it in scripts/gate/asked/<leg>.txt. A leg is green
// with less than there was, when a filter emptied a list or a folder has another name. Its number says so.
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { ROOT } from "../lib/files.ts";

/** By what was asked: 697 of `slg blocks`. */
export type Numbers = Record<string, number>;

/** Less than this part of what is written down is red, and with more than its inverse the file is written anew. */
const SHARE = 0.9;

/** A line of a log that has a number: what it counts, and the number of the whole where a part of the leg ran. */
const COUNTS: [line: RegExp, what: string][] = [
  [/^\s*asked: (\d+) (.+?)(?:, \d+ of them here)?$/gm, ""],
  // nextest, of all tests or up to a failure: `Summary [ 0.3s] 16 tests run: 16 passed, 31 skipped`.
  [/^\s*Summary \[[^\]]*\] (?:\d+\/)?(\d+) tests? run: /gm, "tests"],
  [/^Ran (\d+) tests? across \d+ files?\./gm, "tests"],
  [/^(\d+) checks?: \d+ passed, /gm, "checks"],
  [/^Checked (\d+) files? in /gm, "files for the linter"],
];
/** What nextest leaves to the other parts of a leg. */
const SKIPPED = /^\s*Summary \[[^\]]*\] .*?, (\d+) skipped$/gm;

/** What a log without colours says was asked. `isPart`: another machine has the rest of the leg. */
export function numbersOf(log: string, isPart = false): Numbers {
  const out: Numbers = {};
  const add = (what: string, n: number) => {
    out[what] = (out[what] ?? 0) + n;
  };
  for (const [line, what] of COUNTS) for (const [, n, words] of log.matchAll(line)) add(what || (words as string), Number(n));
  if (isPart) for (const [, n] of log.matchAll(SKIPPED)) add("tests", Number(n));
  return out;
}

const HEAD = "# Written by a green run (bin/check --fix). To ask less than nine tenths of a number, take its line out.\n";

const DIR = "scripts/gate/asked/";
const fileOf = (leg: string): string => `${DIR}${leg}.txt`;

/** Whether a file has the numbers of a leg. No leg reads one, so what is green without it is green with it. */
export const isOfNumbers = (file: string): boolean => file.startsWith(DIR);

export function keptOf(leg: string, root = ROOT): Numbers {
  const file = join(root, fileOf(leg));
  if (!existsSync(file)) return {};
  const lines = readFileSync(file, "utf8")
    .split("\n")
    .filter((line) => line !== "" && !line.startsWith("#"));
  return Object.fromEntries(
    lines.map((line) => {
      const [, n, what] = /^(\d+) (.+)$/.exec(line) ?? [];
      if (what === undefined) throw new Error(`${fileOf(leg)}: \`${line}\` is not a number and what it counts`);
      return [what, Number(n)];
    }),
  );
}

/** Every file is of one of these legs and can be read: no verdict of a leg speaks of it, so it is asked of each run. */
export function readable(legs: string[], root = ROOT): void {
  const dir = join(root, DIR);
  for (const file of existsSync(dir) ? readdirSync(dir) : []) {
    const leg = file.replace(/\.txt$/, "");
    if (!legs.includes(leg)) throw new Error(`${DIR}${file}: there is no leg ${leg}`);
    if (Object.values(keptOf(leg, root)).every((n) => n === 0)) throw new Error(`${DIR}${file}: it has no number`);
  }
}

const textOf = (numbers: Numbers): string =>
  HEAD +
  Object.entries(numbers)
    .sort(([a], [b]) => (a < b ? -1 : 1))
    .map(([what, n]) => `${n} ${what}\n`)
    .join("");

/** What was asked of `now` is much less than what was `kept`, a line each. */
export const less = (kept: Numbers, now: Numbers): string[] =>
  Object.entries(kept)
    .filter(([what, n]) => (now[what] ?? 0) < n * SHARE)
    .map(([what, n]) => `asked ${now[what] ?? 0} ${what}, and there were ${n}`);

/** Whether what is kept lacks one of the numbers, or is far behind it. */
const isStale = (kept: Numbers, now: Numbers): boolean => Object.entries(now).some(([what, n]) => (kept[what] ?? 0) < n * SHARE);

/** `wrong`: why the leg is not green, for its log. `wrote`: the file that has its numbers now. */
export type Counted = { wrong?: string; wrote?: string };

/**
 * Holds what the legs of one run asked against what is written down of them. Several together have one log, so there only
 * their sum is held, of those that have numbers. `writes`: a number that is new or has grown goes into the file, and none
 * gets smaller there, or a tenth less each time would never be red; else a new one is red.
 */
export function counted(legs: string[], log: string, { isPart = false, writes = false, root = ROOT } = {}): Counted {
  const now = numbersOf(log, isPart);
  const all = legs.map((leg) => keptOf(leg, root));
  const kept = all.reduce((sum, one) => {
    for (const [what, n] of Object.entries(one)) sum[what] = (sum[what] ?? 0) + n;
    return sum;
  }, {} as Numbers);
  const files = legs.map(fileOf).join(", ");
  if (Object.values(now).every((n) => n === 0))
    return { wrong: `it does not say how much it asked: scripts/lib/asked.ts and asked.sh print that\n` };
  const gone = less(kept, now);
  if (gone.length > 0) return { wrong: `${gone.join("\n")}: ${files}. If that is meant, take the line out of the file\n` };
  if (legs.length > 1 || !isStale(kept, now)) return {};
  const [leg = ""] = legs;
  if (writes) {
    const file = join(root, fileOf(leg));
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(file, textOf({ ...now, ...Object.fromEntries(Object.entries(kept).filter(([what, n]) => n > (now[what] ?? 0))) }));
    return { wrote: fileOf(leg) };
  }
  const missing = Object.entries(now).filter(([what]) => kept[what] === undefined);
  if (missing.length === 0) return {};
  const lines = missing.map(([what, n]) => `  ${n} ${what}`).join("\n");
  return { wrong: `${fileOf(leg)} lacks what this run asked; bin/check --fix ${leg} writes it:\n${lines}\n` };
}
