// How the queue merges tables: by their rows. Agents that add a row to one index each write in the same place, which is a
// conflict for a merge by lines. Where that merge has one, and every line on all sides is a row, the rows are merged by
// their first cell: what one side alone added, changed or took away is taken, and what both changed stays a conflict.
// A corpus program's `refused` is such a table too: each language takes its own line out.
//
// Git calls it for the files that `attributes` names (git.ts): bun rows.ts %O %A %B %P
import { writeFileSync } from "node:fs";

/** Lines of `<side> <code>`, and comments. */
const isRefused = (path: string): boolean => /(^|\/)refused$/.test(path);

/** What names a row, its first cell as a rule; nothing for a line that is no row, or the line under a head. */
function nameOf(line: string, path: string): string | undefined {
  if (isRefused(path)) return line.startsWith("#") ? line : line.trim().split(/\s+/)[0] || undefined;
  if (path.endsWith(".tsv")) return line.includes("\t") ? line.split("\t")[0] : undefined;
  // A bar in a code span or behind a backslash ends no cell.
  const cell = /^\|((?:[^|`\\]|\\.|`[^`]*`)*)\|.*\|\s*$/.exec(line)?.[1]?.trim();
  return cell && !/^[-: ]*$/.test(cell) ? cell : undefined;
}

/** Rows by name, in their order; nothing when a line is no row, or two have one name. */
function rows(lines: string[], path: string): Map<string, string> | undefined {
  const named = new Map<string, string>();
  for (const line of lines) {
    const name = nameOf(line, path);
    if (name === undefined || named.has(name)) return undefined;
    named.set(name, line);
  }
  return named;
}

/** The rows of both sides; nothing when both changed one, or it is no table. */
function mergeRows(base: string[], ours: string[], theirs: string[], path: string): string[] | undefined {
  const [b, o, t] = [rows(base, path), rows(ours, path), rows(theirs, path)];
  if (!b || !o || !t) return undefined;
  // A row that only they have stands behind the one it stood behind, and behind what landed there before it.
  const order = [...o.keys()];
  let at = order.length;
  for (const name of t.keys()) {
    if (!order.includes(name)) order.splice(at, 0, name);
    at = order.indexOf(name) + 1;
    while (at < order.length && !b.has(order[at] as string) && !t.has(order[at] as string)) at++;
  }
  const merged: string[] = [];
  for (const name of new Set([...order, ...b.keys()])) {
    const [before, our, their] = [b.get(name), o.get(name), t.get(name)];
    if (our !== their && our !== before && their !== before) return undefined;
    const row = our === before ? their : our;
    if (row !== undefined) merged.push(row);
  }
  return merged;
}

/** So long are the marks here that no line of a text is one. */
const MARKS = 40;
const mark = (c: string): string => (c === "|" ? "\\|" : c).repeat(MARKS);
const CONFLICT = new RegExp(`^${mark("<")} .*\\n([^]*?)^${mark("|")} .*\\n([^]*?)^${mark("=")}\\n([^]*?)^${mark(">")} .*\\n`, "gm");

/** Three files merged by lines, then what conflicts by rows; `conflicts` counts what is left, marked in the text. */
export function mergeFiles(base: string, ours: string, theirs: string, path: string): { text: string; conflicts: number } {
  const { exitCode, stdout, stderr } = Bun.spawnSync(["git", "merge-file", "-p", "--diff3", `--marker-size=${MARKS}`, ours, base, theirs]);
  if (exitCode === null || exitCode < 0 || exitCode > 127) throw new Error(`git merge-file: ${stderr.toString().trim()}`);
  const lines = (text: string): string[] => text.split("\n").slice(0, -1);
  let conflicts = 0;
  const text = stdout.toString("latin1").replace(CONFLICT, (_, our: string, before: string, their: string) => {
    const merged = mergeRows(lines(before), lines(our), lines(their), path);
    if (merged) return merged.map((l) => `${l}\n`).join("");
    conflicts++;
    return `<<<<<<< landed\n${our}=======\n${their}>>>>>>> copy\n`;
  });
  return { text, conflicts };
}

if (import.meta.main) {
  const [base = "", ours = "", theirs = "", path = ""] = process.argv.slice(2);
  const { text, conflicts } = mergeFiles(base, ours, theirs, path);
  writeFileSync(ours, text, "latin1"); // byte for byte, whatever the text is written in
  process.exit(conflicts > 0 ? 1 : 0);
}
