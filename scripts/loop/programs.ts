// The larger programs: every mistake that the tables of three proofs of concept hold, and a word that nothing has.
import { cpSync, existsSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { ROOT } from "../lib/files.ts";
import { COPIES, median, SAYS, seconds, type Took, watched } from "./watched.ts";

const POCS = join(ROOT, "pocs");
/** The programs that have a table of mistakes of the kind that is planted here: a text for a text. */
export const TABLED = ["sheet", "chess", "consensus"] as const;

export type Mistake = { name: string; file: string; edits: [string, string][] };

/** The mistakes of a program, from the table that its own gate plants. */
export function mistakesOf(poc: (typeof TABLED)[number]): Mistake[] {
  if (poc === "chess") {
    type Row = { name: string; in: string; edits: [string, string][] };
    const rows: Row[] = JSON.parse(readFileSync(join(POCS, "chess/planted/mistakes.json"), "utf8"));
    return rows.map(({ name, in: module, edits }) => ({ name, file: `chess/${module}.slg`, edits }));
  }
  type Row = { name: string; file: string; from: string; to: string };
  const rows: Row[] = JSON.parse(readFileSync(join(POCS, poc, "mistakes/table.json"), "utf8"));
  return rows.map(({ name, file, from, to }) => ({ name, file, edits: [[from, to]] }));
}

/** `text` with every edit of the mistake, each at the first place it fits, as the gates of the programs plant it. */
export function withMistake(text: string, { name, file, edits }: Mistake): string {
  return edits.reduce((now, [from, to]) => {
    if (!now.includes(from)) throw new Error(`${name}: ${file} has no such text: ${from}`);
    return now.replace(from, () => to);
  }, text);
}

/** `fast`: until the end with `--fail-fast`. */
export type Red = { program: string; mistake: string; first: number; end: number; fast: number };
export type Word = { program: string; word: string; end: number };
type Measured = { mistakes: Red[]; words: Word[] };

/** What is written into a module of its own, by what is unknown in it. */
const WORDS: Record<string, string> = {
  "that nothing has": "fn broken_here() -> Int = nothing_of_this_name;\n",
  "of two libraries": 'rule broken_here() = { out.line("a"); }\n',
};

const middle = (all: Took[], key: "first" | "end"): number => median(all.map((t) => t[key] ?? Number.POSITIVE_INFINITY));

/** A copy of a program under tmp/loop, tested once, so that its passes are kept as after any green run. */
async function green(poc: string, binary: string) {
  const dir = join(COPIES, "programs", poc);
  rmSync(dir, { recursive: true, force: true });
  for (const part of ["src", "libs"])
    if (existsSync(join(POCS, poc, part))) cpSync(join(POCS, poc, part), join(dir, part), { recursive: true });
  const [kept, cache] = [join(dir, "kept"), join(dir, "cache")];
  const test = (cache: string, flags: string[]) => watched([[binary, "test", "src", ...flags]], dir, SAYS, { SPEC_LANG_CACHE: cache });
  const before = await test(kept, []);
  if (before.code !== 0) throw new Error(`${poc}: not green without a mistake: ${before.line ?? `exit ${before.code}`}`);
  /** So often from what that run kept: a second run of the same mistake would find what the first one did. */
  const asked = async (runs: number, ...flags: string[]): Promise<Took[]> => {
    const all: Took[] = [];
    for (let i = 0; i < runs; i++) {
      rmSync(cache, { recursive: true, force: true });
      cpSync(kept, cache, { recursive: true });
      all.push(await test(cache, flags));
    }
    return all;
  };
  return { dir, asked };
}

export async function programs(binary: string, runs: number): Promise<Measured> {
  const out: Measured = { mistakes: [], words: [] };
  const all = readdirSync(POCS).filter((poc) => existsSync(join(POCS, poc, "src")));
  for (const program of all.sort()) {
    const { dir, asked } = await green(program, binary);
    for (const mistake of TABLED.filter((poc) => poc === program).flatMap(mistakesOf)) {
      const path = join(dir, "src", mistake.file);
      const text = readFileSync(path, "utf8");
      writeFileSync(path, withMistake(text, mistake));
      const [whole, fast] = [await asked(runs), await asked(runs, "--fail-fast")];
      writeFileSync(path, text);
      out.mistakes.push({
        program,
        mistake: mistake.name,
        first: middle(whole, "first"),
        end: middle(whole, "end"),
        fast: middle(fast, "end"),
      });
    }
    for (const [word, text] of Object.entries(WORDS)) {
      const path = join(dir, "src/broken_here.slg");
      writeFileSync(path, text);
      const took = await asked(runs);
      rmSync(path);
      const isSaid = took.every((t) => t.line?.startsWith("error["));
      out.words.push({ program, word, end: isSaid ? middle(took, "end") : Number.POSITIVE_INFINITY });
    }
  }
  return out;
}

/** The value that so large a share of them does not pass. */
export const under = (xs: number[], share: number): number =>
  xs.toSorted((a, b) => a - b)[Math.min(xs.length - 1, Math.floor(share * xs.length))] ?? Number.NaN;

/** A row for each program with a table of mistakes and one for all of them, and a row for each program with a word. */
export function tables({ mistakes, words }: Measured): string {
  const row = (name: string, of: Red[]): string => {
    const [first, end, fast] = (["first", "end", "fast"] as const).map((key) => of.map((r) => r[key]));
    const three = (xs: number[] = []) => [median(xs), under(xs, 0.9), Math.max(...xs)].map(seconds).join(", ");
    return `| ${name} | ${of.length} | ${three(first)} | ${three(end)} | ${three(fast)} |`;
  };
  const programs = [...new Set(mistakes.map((r) => r.program))];
  const kinds = [...new Set(words.map((r) => r.word))];
  const word = (program: string, word: string) => seconds(words.find((r) => r.program === program && r.word === word)?.end ?? Number.NaN);
  return [
    "| Program | Mistakes | First word | End | End with `--fail-fast` |",
    "|---|---|---|---|---|",
    ...programs.map((p) =>
      row(
        p,
        mistakes.filter((r) => r.program === p),
      ),
    ),
    row("all", mistakes),
    "",
    `| Program | ${kinds.map((k) => `a word ${k}`).join(" | ")} |`,
    `|---|${kinds.map(() => "---|").join("")}`,
    ...[...new Set(words.map((r) => r.program))].map((p) => `| ${p} | ${kinds.map((k) => word(p, k)).join(" | ")} |`),
  ].join("\n");
}
