// One status for the design, true row by row: the table under "What runs" in docs/idea/README.md.
// A `yes` row names what runs the form, a `refused` row the case that shows the refusal, and every case of
// src/golden/E-UNSUPPORTED/ has a row. So whoever builds a form deletes its case, and the row must follow.
// Usage: bun scripts/docs/status.ts
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { markdownFiles, ROOT } from "../lib/files.ts";
import { stripFences } from "../lib/markdown.ts";

export const STATUS = "docs/idea/README.md";
const HEADING = "## What runs";
const REFUSALS = "E-UNSUPPORTED/";
const COMMAND = "spec-lang ";
/** A status of its own in a design doc: only the table has one. */
const BANNER = "Nothing here runs yet";

export type Row = { form: string; runs: string; shownBy: string[]; line: number };

/** What a row may point at. */
export type Evidence = {
  /** `f01-records` of src/corpus/, `pocs/todo-app`: green on the engine. */
  programs: Set<string>;
  /** `E-UNSUPPORTED/kind-task` of src/golden/. */
  cases: Set<string>;
  /** `test` of `spec-lang test`. */
  commands: Set<string>;
};

/** The rows of the table; a row with nothing after its first cell is a group's title. */
export function rows(text: string): Row[] {
  const lines = stripFences(text).split("\n");
  const start = lines.indexOf(HEADING);
  if (start < 0) return [];
  const length = lines.slice(start + 1).findIndex((l) => l.startsWith("## "));
  const end = length < 0 ? lines.length : start + 1 + length;
  return lines
    .slice(0, end)
    .map((text, i) => ({ text, line: i + 1 }))
    .slice(start)
    .filter(({ text }) => text.startsWith("|"))
    .slice(2)
    .map(({ text, line }) => {
      const [form = "", runs = "", shownBy = ""] = text
        .split(/(?<!\\)\|/)
        .slice(1, -1)
        .map((c) => c.trim());
      return { form, runs, shownBy: shownBy.split(",").flatMap((n) => n.trim() || []), line };
    })
    .filter((r) => r.runs || r.shownBy.length);
}

/** What a row is about: its first cell up to the first semicolon outside of code. What follows says who runs it. */
const subject = (form: string): string => (/^(?:`[^`]*`|[^;`])*/.exec(form)?.[0] ?? form).trim();

/** Rows about a form that an earlier row is about: two agents who each correct one row may leave both. */
function twice(table: Row[]): string[] {
  const first = new Map<string, number>();
  return table.flatMap(({ form, line }) => {
    const about = subject(form);
    const before = first.get(about);
    if (before === undefined) first.set(about, line);
    return before === undefined ? [] : [`${STATUS}:${line}: ${about}: line ${before} has a row for it already`];
  });
}

/** Why `name` does not show that the form runs, or that it is refused. */
function mismatch(name: string, runs: boolean, on: Evidence): string | undefined {
  if (name.startsWith(COMMAND)) {
    const exists = on.commands.has(name.slice(COMMAND.length));
    if (exists === runs) return;
    return exists ? "is a command" : "is not a command";
  }
  if (on.programs.has(name)) return runs ? undefined : "is a green program: it shows no refusal";
  if (!on.cases.has(name)) return "is no program of src/corpus/ or pocs/, and no case of src/golden/";
  if (name.startsWith("E-") === runs) return runs ? "is a refusal" : "is not a refusal";
}

/** Every false or missing row of `text`, the status page. */
export function falseRows(text: string, on: Evidence): string[] {
  const table = rows(text);
  if (!table.length) return [`${STATUS}: no table under "${HEADING}"`];
  const wrong = table.flatMap(({ form, runs, shownBy, line }) => {
    const where = `${STATUS}:${line}: ${form}`;
    if (runs !== "yes" && runs !== "refused") return [`${where}: "${runs}" is neither yes nor refused`];
    if (!shownBy.length) return [`${where}: nothing shows it`];
    return shownBy.flatMap((name) => {
      const why = mismatch(name, runs === "yes", on);
      return why ? [`${where}: ${runs}, but ${name} ${why}`] : [];
    });
  });
  const named = new Set(table.flatMap((r) => r.shownBy));
  const silent = [...on.cases].filter((c) => c.startsWith(REFUSALS) && !named.has(c));
  return [...wrong, ...twice(table), ...silent.map((c) => `${STATUS}: no row names src/golden/${c}`)];
}

function directories(dir: string): string[] {
  return readdirSync(join(ROOT, dir), { withFileTypes: true })
    .filter((e) => e.isDirectory())
    .map((e) => e.name)
    .sort();
}

export function evidence(): Evidence {
  const cli = readFileSync(join(ROOT, "src/crates/cli/src/commands.rs"), "utf8");
  return {
    programs: new Set([...directories("src/corpus"), ...directories("pocs").map((p) => `pocs/${p}`)]),
    cases: new Set(directories("src/golden").flatMap((code) => directories(`src/golden/${code}`).map((name) => `${code}/${name}`))),
    commands: new Set([...cli.matchAll(/^ +name: "([a-z]+)",$/gm)].map((m) => m[1] as string)),
  };
}

/** Everything wrong in this repository: the table, and a doc that carries a status of its own. */
export function problems(): string[] {
  const page = readFileSync(join(ROOT, STATUS), "utf8");
  const banners = markdownFiles(join(ROOT, "docs")).filter((f) => readFileSync(join(ROOT, f), "utf8").includes(BANNER));
  return [...falseRows(page, evidence()), ...banners.map((f) => `${f}: "${BANNER}": link to ${STATUS} instead`)];
}

if (import.meta.main) {
  const found = problems();
  for (const p of found) console.error(p);
  console.log(`status: ${found.length} rows false or missing in ${STATUS}`);
  process.exit(found.length ? 1 : 0);
}
