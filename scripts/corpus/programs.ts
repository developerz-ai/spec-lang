// The programs the judge runs, and what a program of the corpus says about itself in the files next to its source.
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { ROOT } from "../lib/files.ts";
import type { Expected } from "./judge.ts";
import { type Kills, parseKills } from "./kills.ts";
import type { Status } from "./reply.ts";
import { holdsForm, parseRuns, type Runs } from "./runs.ts";

export type Program = {
  name: string;
  /** Its source directory, from the repository root. */
  path: string;
  /** Checks that must not be green. */
  expected: Expected;
  /** Sides that must refuse it, and the code they must give. */
  refused: Map<string, string>;
  /** Codes of the warnings it carries on purpose. */
  warns: Set<string>;
  /** What its app does at a shell, when it says so. */
  runs?: Runs;
  /** What is drawn from while that app is killed. */
  kills?: Kills;
};

/** `spec-lang test`'s options for every program: it has no warning but those it names. */
export const STRICT = ["--deny", "warnings"];

/** The lines of a small table that say something: not blank, not a `#` comment. */
function rows(text: string): string[] {
  return text.split("\n").filter((l) => l.trim() !== "" && !l.startsWith("#"));
}

/** `expected.tsv`: `<check>` TAB `fail|blocked` TAB `<code>`, one line per check that must not be green. */
export function parseExpected(text: string): Expected {
  const expected: Expected = new Map();
  for (const line of rows(text)) {
    const [name = "", status = "", code = "", ...rest] = line.split("\t");
    if (name === "" || (status !== "fail" && status !== "blocked") || code === "" || rest.length > 0)
      throw new Error(`expected.tsv: ${JSON.stringify(line)} is not <check> TAB fail|blocked TAB <code>`);
    if (expected.has(name)) throw new Error(`expected.tsv: ${name} twice`);
    expected.set(name, { status: status as Status, code });
  }
  return expected;
}

/** `refused`: `<side> <code>`, one line per side that must refuse the program. */
export function parseRefused(text: string, sides: string[]): Map<string, string> {
  const refused = new Map<string, string>();
  for (const line of rows(text)) {
    const [side = "", code = "", ...rest] = line.trim().split(/\s+/);
    if (!sides.includes(side) || code === "" || rest.length > 0 || refused.has(side))
      throw new Error(`refused: ${JSON.stringify(line)} is not <side> <code>, a side once, one of ${sides.join(", ")}`);
    refused.set(side, code);
  }
  if (refused.size === 0) throw new Error("refused: no side is left in it, remove the file");
  return refused;
}

/** `warns`: `<code>`, one line per warning the program carries because of what it pins. */
export function parseWarns(text: string): Set<string> {
  const warns = new Set<string>();
  for (const line of rows(text)) {
    const code = line.trim();
    if (!/^[EW](-[A-Z]+)+$/.test(code) || warns.has(code)) throw new Error(`warns: ${JSON.stringify(line)} is not <code>, once`);
    warns.add(code);
  }
  return warns;
}

/** Whether an app of the program keeps a store. */
const keeps = (path: string): boolean =>
  [...new Bun.Glob("**/*.slg").scanSync(path)].some((f) => /^@store\(/m.test(readFileSync(join(path, f), "utf8")));

/** The `runs.txt` of a program: one whose app has a store says what an earlier build left there. */
function runsOf(path: string, text: string, targets: string[]): Runs {
  const runs = parseRuns(text, targets);
  if (keeps(join(ROOT, path)) && !holdsForm(runs.cases))
    throw new Error("runs.txt: its app has a store, and no case begins with one (`<`) and holds what a call makes of it (`=`)");
  return runs;
}

function read(name: string, path: string, sides: string[]): Program {
  const file = (f: string) => (existsSync(join(ROOT, path, f)) ? readFileSync(join(ROOT, path, f), "utf8") : "");
  try {
    const refused = existsSync(join(ROOT, path, "refused")) ? parseRefused(file("refused"), sides) : new Map<string, string>();
    // The LIR evaluator prints no app, and neither does a target that refuses the program.
    const targets = sides.filter((s) => s !== "lir" && !refused.has(s));
    const [runs, kills] = [file("runs.txt"), file("kills.txt")];
    return {
      name,
      path,
      expected: parseExpected(file("expected.tsv")),
      refused,
      warns: parseWarns(file("warns")),
      ...(runs && { runs: runsOf(path, runs, targets) }),
      ...(kills && { kills: parseKills(kills) }),
    };
  } catch (e) {
    throw new Error(`${path}/${(e as Error).message}`);
  }
}

/** The names of the directories in one of the repository. */
function dirs(path: string): string[] {
  return readdirSync(join(ROOT, path), { withFileTypes: true })
    .filter((d) => d.isDirectory())
    .map((d) => d.name);
}

/**
 * Every directory of src/corpus/, what each release kept (`src/kept/1.0.0` is `kept-1-0-0`), the suite of each library that
 * has one (`libs/text/tests` is `libs-text`) and every POC, by name. `sides` are the names a `refused` file may use.
 */
export function programs(sides: string[]): Program[] {
  const suites = dirs("libs").filter((name) => existsSync(join(ROOT, "libs", name, "tests")));
  const pocs = dirs("pocs").filter((name) => existsSync(join(ROOT, "pocs", name, "src")));
  return [
    ...dirs("src/corpus").map((name) => read(name, `src/corpus/${name}`, sides)),
    ...dirs("src/kept").map((name) => read(`kept-${name.replaceAll(".", "-")}`, `src/kept/${name}`, sides)),
    ...suites.map((name) => read(`libs-${name}`, `libs/${name}/tests`, sides)),
    ...pocs.map((name) => read(name, `pocs/${name}/src`, sides)),
  ].sort((a, b) => (a.name < b.name ? -1 : 1));
}

/**
 * CPU seconds that the checks of a program take on all sides together, for those that take long: `--times` of the whole gate
 * on GitHub's machines, 2026-12-23. The others take 3 on average.
 */
const LONG: Record<string, number> = {
  together: 160,
  sheet: 150,
  consensus: 130,
  drone: 90,
  "laws-over-two-traces-that-draw": 65,
  platformer: 55,
  chess: 50,
  "f35-recursive-types": 40,
  "limits-no-end": 40,
};
/** What a program costs beside that: 9 CPU seconds however short it is, and one more for so many bytes of source to build. */
const [ANY, BYTES] = [9, 650];

function cost(p: Program): number {
  const files = readdirSync(join(ROOT, p.path), { recursive: true, encoding: "utf8" }).filter((f) => f.endsWith(".slg"));
  const bytes = files.reduce((n, f) => n + statSync(join(ROOT, p.path, f)).size, 0);
  return ANY + Math.round(bytes / BYTES) + (LONG[p.name] ?? 0);
}

/** So much more than its share a part may get before a program goes to the next. */
const ROOM = 1.1;

/**
 * Part `i` of `n`, from 1, in the order given. Every program is in exactly one, and which one follows from the sources alone:
 * the runners of CI, each with a part, do not talk to each other. The parts cost about the same; and a program stays in its
 * part when another one comes or changes, for the answers of earlier runs are kept by the part. So the long ones are dealt out
 * first, and of each other its name says the part, or the next one that is not full.
 */
export function part(all: Program[], i: number, n: number): Program[] {
  const costs = new Map(all.map((p) => [p, cost(p)]));
  const full = (costs.values().reduce((sum, c) => sum + c, 0) / n) * ROOM;
  const parts = Array.from({ length: n }, () => ({ cost: 0, programs: new Set<Program>() }));
  const long = ({ name }: Program): number => LONG[name] ?? 0;
  for (const p of all.toSorted((a, b) => long(b) - long(a) || (a.name < b.name ? -1 : 1))) {
    const own = costs.get(p) ?? 0;
    const least = parts.reduce((least, part) => (part.cost < least.cost ? part : least));
    const at = Number(Bun.hash(p.name) % BigInt(n));
    const next = [...parts.slice(at), ...parts.slice(0, at)].find((part) => part.cost + own <= full);
    const to = long(p) > 0 ? least : (next ?? least);
    to.programs.add(p);
    to.cost += own;
  }
  return all.filter((p) => parts[i - 1]?.programs.has(p));
}
