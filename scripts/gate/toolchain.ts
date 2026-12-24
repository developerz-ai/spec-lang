// One `spec-lang` binary per state of its sources: tmp/toolchain/<hash>/spec-lang. Every gate, corpus run and POC asks
// for it here, so nothing builds it twice, and a rebuild never swaps the binary under a run that is using it.
// Usage: bin/toolchain [--key]    prints the binary's path (building it when needed), or only its key
import { copyFileSync, existsSync, mkdirSync, readdirSync, renameSync, rmSync, statSync } from "node:fs";
import { join } from "node:path";
import { ROOT } from "../lib/files.ts";
import { Tree } from "./inputs.ts";

const STORE = join(ROOT, "tmp/toolchain");
const KEEP = 5;

export const binaryPath = (key: string): string => join(STORE, key, "spec-lang");

/** The binary for the sources as they are now. SPEC_LANG=<path> names one built elsewhere, and wins. */
export async function toolchain(tree: Tree): Promise<string> {
  const given = process.env.SPEC_LANG;
  if (given) {
    if (!existsSync(given)) throw new Error(`SPEC_LANG=${given}: no such file`);
    return given;
  }
  const key = tree.compiler();
  const path = binaryPath(key);
  if (existsSync(path)) return path;

  console.error("building spec-lang from src/ ...");
  // The profile the tests are built with, so that a laptop builds the crates once for both. Its evaluators are optimised
  // (src/Cargo.toml): a release build answers about a fifth faster and takes twice the processor time to build.
  const build = Bun.spawn(["cargo", "build", "--quiet", "-p", "spec-lang-cli"], {
    cwd: join(ROOT, "src"),
    stdout: "inherit",
    stderr: "inherit",
  });
  if ((await build.exited) !== 0) throw new Error("the toolchain does not build");
  if (new Tree().compiler() !== key) throw new Error("src/ changed while the toolchain was building: run again");

  const targetDir = process.env.CARGO_TARGET_DIR ?? join(ROOT, "src/target");
  mkdirSync(join(STORE, key), { recursive: true });
  const partial = `${path}.${process.pid}`;
  copyFileSync(join(targetDir, "debug/spec-lang"), partial);
  renameSync(partial, path);
  prune(key);
  return path;
}

function prune(current: string): void {
  const others = readdirSync(STORE).filter((k) => k !== current);
  const byAge = others.map((k) => ({ k, at: statSync(join(STORE, k)).mtimeMs })).sort((a, b) => b.at - a.at);
  for (const old of byAge.slice(KEEP - 1)) rmSync(join(STORE, old.k), { recursive: true });
}

if (import.meta.main) {
  try {
    const tree = new Tree();
    console.log(process.argv[2] === "--key" ? tree.compiler() : await toolchain(tree));
  } catch (e) {
    console.error(`bin/toolchain: ${(e as Error).message}`);
    process.exit(1);
  }
}
