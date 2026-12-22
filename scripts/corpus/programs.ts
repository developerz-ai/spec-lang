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

const POCS = ["todo-app", "platformer"];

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

/** Every directory of src/corpus/ and both POCs, by name. `sides` are the names a `refused` file may use. */
export function programs(sides: string[]): Program[] {
  const corpus = readdirSync(join(ROOT, "src/corpus"), { withFileTypes: true }).filter((d) => d.isDirectory());
  return [
    ...corpus.map((d) => read(d.name, `src/corpus/${d.name}`, ["--deny", "warnings"], sides)),
    ...POCS.map((name) => read(name, `pocs/${name}/src`, [], sides)),
  ].sort((a, b) => (a.name < b.name ? -1 : 1));
}
