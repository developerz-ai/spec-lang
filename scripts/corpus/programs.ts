// The programs the judge runs, and what a program of the corpus says about itself in the files next to its source.
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { ROOT } from "../lib/files.ts";
import type { Expected } from "./judge.ts";
import type { Status } from "./reply.ts";

export type Program = {
  name: string;
  /** Its source directory, from the repository root. */
  path: string;
  /** `spec-lang test`'s options for it: a corpus program has no warning. */
  flags: string[];
  /** Checks that must not be green. */
  expected: Expected;
  /** Sides that must refuse it, and the code they must give. */
  refused: Map<string, string>;
};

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
  return refused;
}

function read(name: string, path: string, flags: string[], sides: string[]): Program {
  const file = (f: string) => (existsSync(join(ROOT, path, f)) ? readFileSync(join(ROOT, path, f), "utf8") : "");
  try {
    return { name, path, flags, expected: parseExpected(file("expected.tsv")), refused: parseRefused(file("refused"), sides) };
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
 * Every directory of src/corpus/, the suite of each library that has one (`libs/text/tests` is `libs-text`) and every
 * POC, by name. `sides` are the names a `refused` file may use.
 */
export function programs(sides: string[]): Program[] {
  const strict = ["--deny", "warnings"];
  const suites = dirs("libs").filter((name) => existsSync(join(ROOT, "libs", name, "tests")));
  const pocs = dirs("pocs").filter((name) => existsSync(join(ROOT, "pocs", name, "src")));
  return [
    ...dirs("src/corpus").map((name) => read(name, `src/corpus/${name}`, strict, sides)),
    ...suites.map((name) => read(`libs-${name}`, `libs/${name}/tests`, strict, sides)),
    ...pocs.map((name) => read(name, `pocs/${name}/src`, [], sides)),
  ].sort((a, b) => (a.name < b.name ? -1 : 1));
}
