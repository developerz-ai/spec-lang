// What a run of the gate says about those that are in it: what is red, whose it may be, and what is known of the branch.
import { existsSync, readFileSync } from "node:fs";
import { basename, dirname } from "node:path";
import { redIn, tells } from "../gate/again.ts";

/**
 * As `bin/check --result` writes it; `mended`: the files that its tools changed, made or took away before the legs ran; `due`:
 * with `--list`, the legs that would run. `tree`: what was asked of GitHub, and so what lands; `there`: the legs it was asked;
 * `built`: a toolchain was built here to mend what was red there.
 */
export type Red = { leg: string; failed: string[]; log: string };
export type Result = {
  asked: string[];
  red: Red[];
  mended: string[];
  flaky?: string[];
  due?: string[];
  tree?: string;
  there?: string[];
  built?: true;
};
/** What is red on the branch, until a run says that it is green; `legs`: those that were asked at the commit `on`, here and on GitHub. */
export type Known = { on?: string; red: string[]; legs: string[]; there?: string[] };

/** bin/check ended before it could say what is red: the toolchain does not build, or the machine has no room left. */
export const STOPPED = "bin/check";

/** Names that say nothing about whose file a failure speaks of. */
const COMMON = /^(README\.md|(mod|lib|main|tests|index)\.\w+)$/;

export const names = (red: Red[]): string[] => red.flatMap(redIn).sort();

export const legOf = (name: string): string => name.split(": ")[0] as string;

/**
 * Whether the run shows that what this name of `names` stands for is green. A leg that was not asked says nothing, and
 * one that is red without naming a test or a program ended before it came to them.
 */
export function isGreenIn({ asked, red }: Result, name: string): boolean {
  const leg = legOf(name);
  const test = name === leg ? undefined : name.slice(leg.length + 2);
  const now = red.filter((r) => r.leg === leg); // GitHub asks a leg in parts, each with a word of its own
  if (now.length === 0) return asked.includes(leg);
  return now.every(({ failed }) => failed.length > 0 && (test === undefined || !failed.includes(test)));
}

/** What a failure would call a change to this file: the program it is of, as the judge and the golden tests say it, or the file. */
function namesOf(file: string): string[] {
  const [, program, library] = /^(?:(?:src\/corpus|pocs)\/([^/]+)|libs\/([^/]+))\//.exec(file) ?? [];
  if (program !== undefined) return [program];
  if (file.startsWith("src/golden/")) return [dirname(file).slice("src/golden/".length)];
  const name = basename(file);
  return [...(library === undefined ? [] : [`libs-${library}`]), ...(name.length > 5 && !COMMON.test(name) ? [name] : [])];
}

/** Nor is a test of bun that passed worth a line, or the file it is in, which bun says of every one on GitHub. */
const says = (line: string): boolean => tells(line) && !/^(\(pass\) |::(end)?group::)/.test(line);

/** How far these changed files are from what is red: 0 when its name says one of theirs, 1 when only its log does, else 2. */
export function farness(added: string[], red: Red[]): (files: string[]) => number {
  const logs = red.map((r) => (existsSync(r.log) ? readFileSync(r.log, "utf8").split("\n").filter(says).join("\n") : ""));
  const texts = [added.join("\n"), logs.join("\n")];
  return (files) => {
    const at = texts.findIndex((text) => files.flatMap(namesOf).some((name) => text.includes(name)));
    return at === -1 ? texts.length : at;
  };
}

const TAIL = 40;
const PLACES = 6;

/** Where the compiler points at, a file and its line each: the end of a long log may no longer say it. */
const places = (log: string): string[] => [...new Set([...log.matchAll(/^\s*--> (\S+?:\d+)/gm)].map(([, at = ""]) => at))];

/** What a copy is told: what is newly red, and the end of the logs that speak of it. `open`: what may have been red before. */
export function refusal(added: string[], red: Red[], open: string[] = []): string {
  const logs = red
    .filter((r) => existsSync(r.log) && redIn(r).some((name) => added.includes(name)))
    .map((r) => {
      const log = readFileSync(r.log, "utf8").trimEnd();
      const at = places(log)
        .slice(0, PLACES)
        .map((place) => `at ${place}\n`);
      return `--- ${r.log}\n${at.join("")}${log.split("\n").filter(says).slice(-TAIL).join("\n")}`;
    });
  const why = red.some((r) => r.leg === STOPPED)
    ? "NOT landed: bin/check stopped before it could say what is red, by the copy or by this machine:"
    : "NOT landed, red with your change and green without it:";
  const beside = open.length > 0 ? ["Red too, and nobody has asked whether it is without your change:", ...open.map((o) => `  ${o}`)] : [];
  return [why, ...added.map((a) => `  ${a}`), ...beside, ...logs].join("\n");
}
