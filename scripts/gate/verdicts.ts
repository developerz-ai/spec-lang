// Green verdicts, by input hash. On a laptop they live in tmp/gate/green/; in CI each is a cache entry whose key
// carries the hash (scope.ts reads them). Only green is remembered: a red leg always runs again.
import { existsSync, mkdirSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { ROOT } from "../lib/files.ts";

const DIR = join(ROOT, "tmp/gate/green");
const KEEP = 20; // hashes remembered per leg: enough to switch branches back and forth

export const greenKey = (leg: string, hash: string): string => `green-${leg}-${hash}`;

export function isGreen(leg: string, hash: string, dir = DIR): boolean {
  return existsSync(join(dir, greenKey(leg, hash)));
}

export function markGreen(leg: string, hash: string, dir = DIR): void {
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, greenKey(leg, hash)), "");
  const prefix = `green-${leg}-`;
  const mine = readdirSync(dir).filter((f) => f.startsWith(prefix) && f.length === prefix.length + hash.length);
  const byAge = mine.map((f) => ({ f, at: statSync(join(dir, f)).mtimeMs })).sort((a, b) => b.at - a.at);
  for (const old of byAge.slice(KEEP)) rmSync(join(dir, old.f));
}
