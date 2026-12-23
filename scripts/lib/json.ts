// Small states in files, which several processes read and write.
import { existsSync, mkdirSync, readFileSync, renameSync, writeFileSync } from "node:fs";
import { dirname } from "node:path";

export const readJson = <T>(path: string): T | undefined => (existsSync(path) ? (JSON.parse(readFileSync(path, "utf8")) as T) : undefined);

/** A file that is there whole or not at all, whenever its writer is killed. */
export function writeJson(path: string, value: unknown): void {
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(`${path}.new-${process.pid}`, JSON.stringify(value));
  renameSync(`${path}.new-${process.pid}`, path);
}
