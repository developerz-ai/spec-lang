// Keeps what a project of this version has on its disk, for every later one to read: src/kept/<version>/. bump.ts does it.
// Usage: bun scripts/release/keep.ts    for the version of this commit
import { cpSync, readdirSync, rmSync } from "node:fs";
import { join } from "node:path";
import { Tree } from "../gate/inputs.ts";
import { toolchain } from "../gate/toolchain.ts";
import { ROOT } from "../lib/files.ts";
import { version } from "./version.ts";

/** Its runs.txt has, byte for byte, the store that each language writes and reads (scripts/corpus/README.md). */
const PROGRAM = "src/corpus/app-store";
const KEPT = "src/kept";

/** The program, a lock file that knows an earlier name, and a ledger. Those of another major version go: nothing reads them. */
export function keep(binary: string, version: string): string {
  const major = (of: string) => of.split(".")[0];
  for (const { name } of readdirSync(join(ROOT, KEPT), { withFileTypes: true }).filter((entry) => entry.isDirectory())) {
    if (name === version || major(name) !== major(version)) rmSync(join(ROOT, KEPT, name), { recursive: true });
  }
  const dir = `${KEPT}/${version}`;
  cpSync(join(ROOT, PROGRAM), join(ROOT, dir), { recursive: true });
  for (const args of [
    ["edit", dir, "--rename", "shelf.books.list", "--to", "all"],
    ["prove", dir],
  ]) {
    const { exitCode, stdout, stderr } = Bun.spawnSync([binary, ...args], { cwd: ROOT });
    if (exitCode !== 0) throw new Error(`spec-lang ${args.join(" ")}: exit ${exitCode}\n${stdout}${stderr}`);
  }
  return dir;
}

if (import.meta.main) console.log(keep(await toolchain(new Tree()), version()));
