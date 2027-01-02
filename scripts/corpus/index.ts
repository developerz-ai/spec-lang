// The index of the corpus, the tables of src/corpus/README.md: each program there has a row with how many checks it has, how
// many of them are not green, and what it pins. The judge holds it, for it has just run the checks; --index writes it.
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { ROOT } from "../lib/files.ts";
import type { Checks } from "./judge.ts";
import type { Program } from "./programs.ts";

export const INDEX = "src/corpus/README.md";
/** A row: its name, which may be a link, then its count. */
const ROW = /^\| (?:`([\w-]+)`|\[`([\w-]+)`\]\([^)]*\)) \| (\d+[^|]*) \|/;

export type Entry = { name: string; count: string; pins: () => string };
type Wrong = { name: string; says: string };

/** `6 (5 fail)`: the checks that ran, and how those ended that were not green; the judge holds that against the program. */
export function countOf(checks: Checks): string {
  const of = (status: string): number => [...checks.values()].filter((c) => c.status === status).length;
  const [fail, blocked] = [of("fail"), of("blocked")];
  const notes = [fail > 0 ? `${fail} fail${fail === 1 ? "s" : ""}` : "", blocked > 0 ? `${blocked} blocked` : ""].filter(Boolean);
  return notes.length > 0 ? `${checks.size} (${notes.join(", ")})` : String(checks.size);
}

/** The first sentence that a program says of itself, as a cell. */
export function pinned(text: string, name: string): string {
  const said = /^\/\/ ?(.*(?:\n\/\/ ?.+)*)/m.exec(text)?.[1]?.replace(/\n\/\/ ?/g, " ") ?? "";
  const [first = ""] = said.replace(new RegExp(`^${name}( pins)?: *`), "").split(/(?<=\.)\s/, 1);
  return first.replace(/\.$/, "").replaceAll("|", "\\|") || "TODO: what it pins";
}

export function entryOf(program: Program, checks: Checks): Entry {
  const dir = join(ROOT, program.path);
  const text = (): string =>
    readFileSync(
      join(
        dir,
        readdirSync(dir)
          .filter((f) => f.endsWith(".slg"))
          .sort()[0] ?? "",
      ),
      "utf8",
    );
  return { name: program.name, count: countOf(checks), pins: () => pinned(text(), program.name) };
}

/** The rows of what was judged: none of a program that the engine does not take as it says, for not all of its checks have run. */
export const entriesOf = (judged: { program: Program; engine?: Checks; red: string[] }[]): Entry[] =>
  judged.flatMap(({ program, engine, red }) =>
    engine !== undefined && red.length === 0 && program.path.startsWith("src/corpus/") ? [entryOf(program, engine)] : [],
  );

/** The text with a row for each entry that says its count, and what was wrong with it. A new row stands behind the last of its kind. */
export function indexed(text: string, entries: Entry[]): { text: string; wrong: Wrong[] } {
  const lines = text.split("\n");
  const wrong: Wrong[] = [];
  const nameOf = (line: string): string | undefined => ROW.exec(line)?.slice(1, 3).find(Boolean);
  for (const { name, count, pins } of entries) {
    const at = lines.findIndex((line) => nameOf(line) === name);
    if (at >= 0) {
      const line = lines[at] as string;
      const said = ROW.exec(line)?.[3] as string;
      if (said === count) continue;
      wrong.push({ name, says: `${said} in its row, and it has ${count}` });
      lines[at] = line.replace(`| ${said} |`, `| ${count} |`);
      continue;
    }
    wrong.push({ name, says: "no row" });
    const kind = name.split("-")[0];
    const those = (is: (other: string) => boolean): number => lines.findLastIndex((line) => is(nameOf(line) ?? ""));
    const behind = those((other) => other.split("-")[0] === kind);
    lines.splice(
      (behind >= 0 ? behind : those((other) => other !== "" && !/^p\d+-/.test(other))) + 1,
      0,
      `| \`${name}\` | ${count} | ${pins()} |`,
    );
  }
  return { text: lines.join("\n"), wrong };
}
