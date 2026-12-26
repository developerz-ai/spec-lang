// A line in front of a lock: who came first has it first. The lock alone goes to whoever asks at the right moment, and with
// ten in front of it somebody waits for hours.
import { existsSync, mkdirSync, readdirSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { alive, nameOf, tryLock } from "../lib/lock.ts";

const folderOf = (path: string): string => `${path}.line`;

/** Those in the line in front of the lock at `path` now, the first first. One whose process has ended is taken out. */
export function waiting(path: string): string[] {
  const dir = folderOf(path);
  if (!existsSync(dir)) return [];
  return readdirSync(dir)
    .sort()
    .filter((place) => {
      const name = (() => {
        try {
          return readFileSync(join(dir, place), "utf8");
        } catch {
          return ""; // its turn has come this moment
        }
      })();
      if (name === "" || alive(name)) return name !== "";
      rmSync(join(dir, place), { force: true });
      return false;
    });
}

/** Take the lock file at `path` when it is this one's turn; gives how to release it. `onWait` hears how many are before it. */
export async function inLine(path: string, onWait: (before: number) => void, at = Date.now()): Promise<() => void> {
  const dir = folderOf(path);
  mkdirSync(dir, { recursive: true });
  const place = `${String(at).padStart(15, "0")}-${process.pid}-${crypto.randomUUID().slice(0, 8)}`;
  // It has its name from its first moment: one without would be taken for gone.
  const own = `${path}.${place}`;
  writeFileSync(own, nameOf(process.pid));
  renameSync(own, join(dir, place));
  try {
    for (let told = -1; ; await Bun.sleep(200)) {
      const before = waiting(path).indexOf(place);
      const release = before <= 0 ? await tryLock(path) : undefined;
      if (release) return release;
      if (before !== told) onWait(before);
      told = before;
    }
  } finally {
    rmSync(join(dir, place), { force: true });
  }
}
