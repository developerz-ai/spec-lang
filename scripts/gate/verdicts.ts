// Green verdicts, by input hash. On a laptop they live in tmp/gate/green/; in CI each is a cache entry whose key
// carries the hash (scope.ts reads them). Only green is remembered: a red leg always runs again.
import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { ROOT } from "../lib/files.ts";

const DIR = join(ROOT, "tmp/gate/green");
const NOTES = join(ROOT, "tmp/gate/last");
const KEEP = 20; // hashes remembered per leg: enough to switch branches back and forth

const GREEN = "green-";

export const greenKey = (leg: string, hash: string): string => `${GREEN}${leg}-${hash}`;

/** The verdicts that one cache entry of CI records: those of all legs its job ran green, `green-<leg>-<hash>+<leg>-<hash>`. */
export const keptIn = (key: string): string[] =>
  key.startsWith(GREEN)
    ? key
        .slice(GREEN.length)
        .split("+")
        .map((one) => GREEN + one)
    : [];

export function isGreen(leg: string, hash: string, dir = DIR): boolean {
  return existsSync(join(dir, greenKey(leg, hash)));
}

export function markGreen(leg: string, hash: string, dir = DIR): void {
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, greenKey(leg, hash)), "");
  const prefix = greenKey(leg, "");
  const mine = readdirSync(dir).filter((f) => f.startsWith(prefix) && f.length === prefix.length + hash.length);
  const byAge = mine.map((f) => ({ f, at: statSync(join(dir, f)).mtimeMs })).sort((a, b) => b.at - a.at);
  for (const old of byAge.slice(KEEP)) rmSync(join(dir, old.f));
}

/** The last green run of a leg here: what every file it read was, and how long it took. It explains, and decides nothing. */
export type Last = { files: Record<string, string>; ms: number };

const lastPath = (leg: string, dir: string): string => join(dir, `last-${leg}.json`);

export function lastGreen(leg: string, dir = NOTES): Last | undefined {
  const path = lastPath(leg, dir);
  return existsSync(path) ? (JSON.parse(readFileSync(path, "utf8")) as Last) : undefined;
}

export function noteGreen(leg: string, last: Last, dir = NOTES): void {
  mkdirSync(dir, { recursive: true });
  writeFileSync(lastPath(leg, dir), JSON.stringify(last));
}

/** Why a leg has to run: the files that changed, came or went since it was last green; before that, those `ofMain`, since main. */
export function why(last: Last | undefined, files: Record<string, string>, ofMain?: string[]): string {
  const some = (changed: string[]) => `${changed.slice(0, 2).join(", ")}${changed.length > 2 ? ` and ${changed.length - 2} more` : ""}`;
  if (last === undefined) return ofMain ? `${some(ofMain)}, changed since main` : "never green here";
  const paths = new Set([...Object.keys(last.files), ...Object.keys(files)]);
  const changed = [...paths].filter((f) => last.files[f] !== files[f]).sort();
  return changed.length === 0 ? "its commands changed, or it is asked for again" : some(changed);
}
