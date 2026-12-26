// A printed project says which packages of others it is built with. A lock that is not right is to end the build: mended there,
// it would name whatever is new on that day, and nobody would hear of it.
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { BUILD_LIMITS, capture } from "../corpus/process.ts";
import type { Judge } from "./judge.ts";

/**
 * By language: its lock, the same as it was before the project asked for what it asks for now, and what is run. Such a lock is
 * well formed: whoever does not hold to it writes it anew and says nothing. Ruby is printed without a lock, C++ has no packages.
 */
const LOCKS: Readonly<Record<string, { file: string; older: (lock: string) => string; script: string }>> = {
  rust: { file: "Cargo.lock", older: (lock) => lock.replace(' "zeroize",\n', ""), script: "bin/build" },
  ts: {
    file: "bun.lock",
    older: (lock) => lock.replace(/"typescript": "[^"]+"/, '"typescript": "5.0.2"').replace(/"typescript@[^"]+"/, '"typescript@5.0.2"'),
    script: "bin/check",
  },
};

export async function locked(project: string, target: string, is: Judge["is"]): Promise<void> {
  const lock = LOCKS[target];
  if (lock === undefined) return;
  const file = join(project, lock.file);
  const right = readFileSync(file, "utf8");
  const older = lock.older(right);
  if (older === right) throw new Error(`${file} has not what is to be older in it`);
  writeFileSync(file, older);
  try {
    const { code } = await capture([join(project, lock.script)], BUILD_LIMITS);
    is(`${lock.script} with an older ${lock.file}`, code === 0, false);
    is(`${lock.file} is as it was`, readFileSync(file, "utf8") === older, true);
  } finally {
    writeFileSync(file, right);
  }
}
