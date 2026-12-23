// CHANGELOG.md, in the form of keepachangelog.com: the notes of a release are cut from it.
// Usage: bun scripts/release/changelog.ts [version]   prints what it says of that version, of the one in src/Cargo.toml when none
// is named; exit 1 when that has no date yet, for then it is not ready to be released.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { ROOT } from "../lib/files.ts";
import { version } from "./version.ts";

export const CHANGELOG = join(ROOT, "CHANGELOG.md");

/** `date`: when it was released, none yet for the one that is being written. */
export type Section = { version: string; date?: string; text: string };

/** The sections, the newest first, as they stand. */
export function sections(changelog: string): Section[] {
  const [, ...parts] = changelog.replace(/^\[[^\]]+\]: .*\n?/gm, "").split(/^## /m);
  return parts.map((part) => {
    const end = part.indexOf("\n");
    const head = /^\[(\d+\.\d+\.\d+|Unreleased)\](?: - (\d{4}-\d{2}-\d{2}|unreleased))?$/.exec(part.slice(0, end));
    if (!head)
      throw new Error(`CHANGELOG.md: "## ${part.slice(0, end)}" is not "## [1.2.3] - 2026-01-31", "- unreleased" or "## [Unreleased]"`);
    const [, version = "", date] = head;
    return { version, ...(date && date !== "unreleased" ? { date } : {}), text: part.slice(end).trim() };
  });
}

export function notes(changelog: string, of: string): string {
  const found = sections(changelog).find((s) => s.version === of);
  if (!found?.text) throw new Error(`CHANGELOG.md says nothing of ${of}`);
  if (!found.date) throw new Error(`CHANGELOG.md: ${of} has no date: bun scripts/release/bump.ts ${of} sets it`);
  return found.text;
}

if (import.meta.main) {
  try {
    console.log(notes(readFileSync(CHANGELOG, "utf8"), process.argv[2] ?? version()));
  } catch (e) {
    console.error((e as Error).message);
    process.exit(1);
  }
}
