// How the queue merges tables: by their rows. Agents that add a row to one index each write in the same place, which is a
// conflict for a merge by lines. Where that merge has one, and every line on all sides is a row, the rows are merged by
// their first cell: what one side alone added, changed or took away is taken, and what both changed stays a conflict.
// A row whose first cell both sides wrote anew is one of those: by its name alone it would be kept twice, saying two things.
// A corpus program's `refused` is such a table too: each language takes its own line out.
// And llms.txt, whose rows end with the size of a page: two agents who write in one page renew one number, and neither is
// right once both have landed. The larger is taken, and the leg `docs` renews it when it is off.
// So is a printer's list of the forms it does not print yet, in its `pending.rs`. There the place of a name says nothing, so
// the list is merged as a whole and before the text around it: a name that one side moved is not lost and not kept twice.
//
// Git calls it for the files that `attributes` names (git.ts): bun rows.ts %O %A %B %P
import { readFileSync, writeFileSync } from "node:fs";

/** Lines of `<side> <code>`, and comments. */
const isRefused = (path: string): boolean => /(^|\/)refused$/.test(path);

const isPending = (path: string): boolean => /(^|\/)pending\.rs$/.test(path);
const LIST = /(?<= = &\[\n)(?: {4}\w+,\n)+(?=\];)/g;

/** Lines of `- [name](page): what it is (12 kB)`. */
const isSized = (path: string): boolean => /(^|\/)llms\.txt$/.test(path);
const SIZE = / \((\d+) kB\)$/;

/** One row of both, with the larger of their sizes; nothing when what they say of the page differs in two ways, or one took it or its size away. */
function sizedOf(before: string | undefined, our: string | undefined, their: string | undefined): string | undefined {
  if (our === undefined || their === undefined) return undefined;
  const [b, o, t] = [before, our, their].map((line) => line?.replace(SIZE, ""));
  if (o !== t && o !== b && t !== b) return undefined;
  const sizes = [our, their].flatMap((line) => SIZE.exec(line)?.[1] ?? []).map(Number);
  return sizes.length === 2 ? `${o === b ? t : o} (${Math.max(...sizes)} kB)` : undefined;
}

/** What names a row, its first cell as a rule; nothing for a line that is no row, or the line under a head. */
function nameOf(line: string, path: string): string | undefined {
  if (isPending(path)) return /^ {4}(\w+),$/.exec(line)?.[1];
  if (isRefused(path)) return line.startsWith("#") ? line : line.trim().split(/\s+/)[0] || undefined;
  if (isSized(path)) return /^- \[([^\]]+)\]\(/.exec(line)?.[1];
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

/** The new rows of a side and the rows that both took away, by the last row before them that all three have. */
function places(side: Iterable<string>, kept: Set<string>, wanted: (name: string) => boolean): Map<string, string[]> {
  const found = new Map<string, string[]>();
  let behind = "";
  for (const name of side) {
    if (kept.has(name)) behind = name;
    else if (wanted(name)) found.set(behind, [...(found.get(behind) ?? []), name]);
  }
  return found;
}

/** Whether both sides took a row away and each put another in its place: one row, named anew in two ways. */
function namedTwice(b: Map<string, string>, o: Map<string, string>, t: Map<string, string>): boolean {
  const kept = new Set([...b.keys()].filter((name) => o.has(name) && t.has(name)));
  const gone = places(b.keys(), kept, (name) => !o.has(name) && !t.has(name));
  const our = places(o.keys(), kept, (name) => !b.has(name) && !t.has(name));
  const their = places(t.keys(), kept, (name) => !b.has(name) && !o.has(name));
  return [...gone.keys()].some((behind) => our.has(behind) && their.has(behind));
}

/** The rows of both sides; nothing when both changed one, or it is no table. */
function mergeRows(base: string[], ours: string[], theirs: string[], path: string): string[] | undefined {
  const [b, o, t] = [rows(base, path), rows(ours, path), rows(theirs, path)];
  if (!b || !o || !t) return undefined;
  if (!isPending(path) && namedTwice(b, o, t)) return undefined;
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
    const both = our !== their && our !== before && their !== before;
    const row = both ? (isSized(path) ? sizedOf(before, our, their) : undefined) : our === before ? their : our;
    if (both && row === undefined) return undefined;
    if (row !== undefined) merged.push(row);
  }
  return merged;
}

const lines = (text: string): string[] => text.split("\n").slice(0, -1);
const textOf = (rows: string[]): string => rows.map((l) => `${l}\n`).join("");

/** Gives the three files the list that both sides want: by the alphabet if one of them has it so, else in the order of ours. */
function mergeList(files: [string, string, string], path: string): void {
  const texts = files.map((file) => readFileSync(file, "latin1"));
  const [base, ours, theirs, ...more] = texts.flatMap((text) => text.match(LIST) ?? []).map(lines);
  if (!base || !ours || !theirs || more.length > 0 || texts.some((text) => !text.match(LIST))) return;
  const merged = mergeRows(base, ours, theirs, path);
  if (!merged || merged.length === 0) return;
  if ([ours, theirs].some((side) => side.join() === side.toSorted().join())) merged.sort();
  for (const [i, file] of files.entries()) writeFileSync(file, (texts[i] as string).replace(LIST, textOf(merged)), "latin1");
}

/** So long are the marks here that no line of a text is one. */
const MARKS = 40;
const mark = (c: string): string => (c === "|" ? "\\|" : c).repeat(MARKS);
const CONFLICT = new RegExp(`^${mark("<")} .*\\n([^]*?)^${mark("|")} .*\\n([^]*?)^${mark("=")}\\n([^]*?)^${mark(">")} .*\\n`, "gm");

/** Three files merged by lines, then what conflicts by rows; `conflicts` counts what is left, marked in the text. */
export function mergeFiles(base: string, ours: string, theirs: string, path: string): { text: string; conflicts: number } {
  if (isPending(path)) mergeList([base, ours, theirs], path);
  const { exitCode, stdout, stderr } = Bun.spawnSync(["git", "merge-file", "-p", "--diff3", `--marker-size=${MARKS}`, ours, base, theirs]);
  if (exitCode === null || exitCode < 0 || exitCode > 127) throw new Error(`git merge-file: ${stderr.toString().trim()}`);
  let conflicts = 0;
  const text = stdout.toString("latin1").replace(CONFLICT, (_, our: string, before: string, their: string) => {
    const merged = mergeRows(lines(before), lines(our), lines(their), path);
    if (merged) return textOf(merged);
    conflicts++;
    return `<<<<<<< landed\n${our}=======\n${their}>>>>>>> copy\n`;
  });
  return { text, conflicts };
}

if (import.meta.main) {
  const [base = "", ours = "", theirs = "", path = ""] = process.argv.slice(2);
  try {
    if ([base, ours, theirs].some((file) => readFileSync(file).includes(0))) process.exit(1); // no text: a conflict, as git has it
    const { text, conflicts } = mergeFiles(base, ours, theirs, path);
    writeFileSync(ours, text, "latin1"); // byte for byte, whatever the text is written in
    process.exit(conflicts > 0 ? 1 : 0);
  } catch (e) {
    console.error(`rows.ts: ${path}: ${(e as Error).message}`);
    process.exit(255); // to git a fault, as all above 128 is, and no conflict
  }
}
