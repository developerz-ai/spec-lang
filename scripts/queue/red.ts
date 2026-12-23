// What a run of the gate says about those that are in it: what is red, whose it may be, and what is known of the branch.
import { existsSync, readFileSync } from "node:fs";
import { basename, dirname } from "node:path";
import { redIn, tells } from "../gate/again.ts";

/** As `bin/check --result` writes it. */
export type Red = { leg: string; failed: string[]; log: string };
export type Result = { asked: string[]; red: Red[]; flaky?: string[] };
/** What is red on the branch, until a run says that it is green; `legs`: those that were asked at the commit `on`. */
export type Known = { on?: string; red: string[]; legs: string[] };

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
  const now = red.find((r) => r.leg === leg);
  if (now === undefined) return asked.includes(leg);
  return now.failed.length > 0 && (test === undefined || !now.failed.includes(test));
}

/** What a failure would call a change to this file: the program it is of, as the judge and the golden tests say it, or the file. */
function namesOf(file: string): string[] {
  const [, program, library] = /^(?:(?:src\/corpus|pocs)\/([^/]+)|libs\/([^/]+))\//.exec(file) ?? [];
  if (program !== undefined) return [program];
  if (file.startsWith("src/golden/")) return [dirname(file).slice("src/golden/".length)];
  const name = basename(file);
  return [...(library === undefined ? [] : [`libs-${library}`]), ...(name.length > 5 && !COMMON.test(name) ? [name] : [])];
}

/** How far these changed files are from what is red: 0 when its name says one of theirs, 1 when only its log does, else 2. */
export function farness(added: string[], red: Red[]): (files: string[]) => number {
  const logs = red.map((r) => (existsSync(r.log) ? readFileSync(r.log, "utf8").split("\n").filter(tells).join("\n") : ""));
  const texts = [added.join("\n"), logs.join("\n")];
  return (files) => {
    const at = texts.findIndex((text) => files.flatMap(namesOf).some((name) => text.includes(name)));
    return at === -1 ? texts.length : at;
  };
}

const TAIL = 40;

/** What a copy is told: what is newly red, and the end of the logs that speak of it. */
export function refusal(added: string[], red: Red[]): string {
  const logs = red
    .filter((r) => existsSync(r.log) && redIn(r).some((name) => added.includes(name)))
    .map((r) => `--- ${r.log}\n${readFileSync(r.log, "utf8").trimEnd().split("\n").filter(tells).slice(-TAIL).join("\n")}`);
  const why = red.some((r) => r.leg === STOPPED)
    ? "NOT landed: bin/check stopped before it could say what is red, by the copy or by this machine:"
    : "NOT landed, red with your copy and green without it:";
  return [why, ...added.map((a) => `  ${a}`), ...logs].join("\n");
}
