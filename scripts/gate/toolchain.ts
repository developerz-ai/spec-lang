// One `spec-lang` binary per state of its sources: tmp/toolchain/<hash>/spec-lang. Every gate, corpus run and POC asks
// for it here, so nothing builds it twice, and a rebuild never swaps the binary under a run that is using it.
// Usage: bin/toolchain [--key]    prints the binary's path (building it when needed), or only its key
import { spawn } from "node:child_process";
import { once } from "node:events";
import { copyFileSync, existsSync, mkdirSync, readdirSync, renameSync, rmSync, statSync } from "node:fs";
import { join } from "node:path";
import { createInterface } from "node:readline";
import { ROOT } from "../lib/files.ts";
import { Tree } from "./inputs.ts";

const STORE = join(ROOT, "tmp/toolchain");
const KEEP = 5;
/** How often a build says that it goes on: without a word for minutes it looks as if it hung. */
const ALIVE = 15_000;
/** What cargo says of its steps, which are counted instead of shown. That it waits for another build is shown. */
const STEP = /^ *(Compiling|Downloading|Downloaded|Updating|Locking|Adding|Finished) /;

/** What cargo calls it on this system. */
const BINARY = process.platform === "win32" ? "spec-lang.exe" : "spec-lang";

export const binaryPath = (key: string): string => join(STORE, key, BINARY);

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

  // Before anything is built: without a linker cargo says so after half a minute, below the names of the crates.
  if (Bun.spawnSync(["bash", join(ROOT, "scripts/setup/tools.sh"), "need", "cargo", "cc"], { stderr: "inherit" }).exitCode !== 0)
    throw new Error("the toolchain cannot be built without that");
  console.error("building spec-lang from src/: a minute or two on a machine with nothing else to do");
  // The profile the tests are built with, so that a laptop builds the crates once for both. Its evaluators are optimised
  // (src/Cargo.toml): a release build answers about a fifth faster and takes twice the processor time to build.
  const build = spawn("cargo", ["build", "-p", "spec-lang-cli"], {
    cwd: join(ROOT, "src"),
    stdio: ["ignore", "inherit", "pipe"],
  });
  const ended = once(build, "close");
  const began = performance.now();
  let crates = 0;
  const alive = setInterval(() => {
    console.error(`  still building: ${Math.round((performance.now() - began) / 1000)} s, ${crates} crates begun`);
  }, ALIVE);
  let said = "";
  try {
    for await (const line of createInterface({ input: build.stderr })) {
      const step = STEP.exec(line)?.[1];
      if (step === "Compiling") crates++;
      if (step !== undefined) continue;
      said += `${line}\n`;
      console.error(line);
    }
  } finally {
    clearInterval(alive);
  }
  // Again at the end: bin/check says this last, below the legs that ended since.
  const [code] = await ended;
  if (code !== 0) throw new Error(`the toolchain does not build: ${/^error.*$/m.exec(said)?.[0] ?? "see above"}`);
  if (new Tree().compiler() !== key) throw new Error("src/ changed while the toolchain was building: run again");

  const targetDir = process.env.CARGO_TARGET_DIR ?? join(ROOT, "src/target");
  mkdirSync(join(STORE, key), { recursive: true });
  const partial = `${path}.${process.pid}`;
  copyFileSync(join(targetDir, "debug", BINARY), partial);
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
