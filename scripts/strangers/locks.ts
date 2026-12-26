// A printed project says which packages of others it is built with. A lock that is not right is to end the build: mended there,
// it would name whatever is new on that day, and nobody would hear of it.
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { BUILD_LIMITS, capture } from "../corpus/process.ts";
import type { Judge } from "./judge.ts";

/** By language: its lock, a line that it cannot do without, and what is run. Ruby is printed without a lock, C++ has no packages. */
const LOCKS: Readonly<Record<string, { file: string; line: string; script: string }>> = {
  rust: { file: "Cargo.lock", line: ' "zeroize",\n', script: "bin/build" },
  ts: { file: "bun.lock", line: '    "undici-types": [', script: "bin/check" },
};

export async function locked(project: string, target: string, is: Judge["is"]): Promise<void> {
  const lock = LOCKS[target];
  if (lock === undefined) return;
  const file = join(project, lock.file);
  const right = readFileSync(file, "utf8");
  const [start, end] = [right.indexOf(lock.line), right.indexOf("\n", right.indexOf(lock.line)) + 1];
  if (start < 0) throw new Error(`${file} has no line ${JSON.stringify(lock.line)}`);
  const wrong = right.slice(0, start) + right.slice(end);
  writeFileSync(file, wrong);
  try {
    const { code } = await capture([join(project, lock.script)], BUILD_LIMITS);
    is(`${lock.script} with a line less in ${lock.file}`, code === 0, false);
    is(`${lock.file} is as it was`, readFileSync(file, "utf8") === wrong, true);
  } finally {
    writeFileSync(file, right);
  }
}
