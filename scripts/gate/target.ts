// What cargo built in an earlier run of CI, made good for this checkout. Cargo asks the clock whether a source is newer
// than what was built from it, and a checkout makes every file new. So a run leaves beside what it built the hash of
// every file and since when it has that content; the next one gives those dates back to the files that are still the
// same, and the others keep their new one. Then cargo builds what has changed and all that stands on it, as it does on a
// laptop, and what an earlier run failed to build again is still older than its source.
//
//   bun scripts/gate/target.ts key <job>   the lines of $GITHUB_OUTPUT for the cache: `key` of these sources, `prefix` of any,
//                                          `save`: whether this job is the one that keeps it, of a leg in several parts
//   bun scripts/gate/target.ts reuse       after src/target was restored, before cargo runs
//   bun scripts/gate/target.ts keep <job>  after cargo ran, before src/target is saved
import { existsSync, readdirSync, readFileSync, rmSync, statSync, utimesSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { ROOT } from "../lib/files.ts";
import { Tree } from "./inputs.ts";
import { LEGS } from "./legs.ts";

const KEPT = "src/target/sources.json";
/** What cargo and the build scripts read of the repository. */
const SOURCES = ["src/crates/**", "src/Cargo.{toml,lock}", "src/.cargo/**", "libs/**", "docs/idea/25-grammar.md", "rust-toolchain.toml"];

/** By path, of a file and of a folder: what is in it, and since when (milliseconds). */
type Sources = Record<string, { is: string; since: number }>;

/** What is in every file, and in every folder: a build script is told of a file that comes or goes by its folder. */
function contents(tree: Tree): Map<string, string> {
  const files = Object.entries(tree.hashes());
  const inside = new Map<string, Set<string>>();
  for (let [path] of files) {
    for (let dir = dirname(path); dir !== "."; path = dir, dir = dirname(dir)) {
      inside.set(dir, (inside.get(dir) ?? new Set()).add(path));
    }
  }
  return new Map([...files, ...[...inside].map(([dir, names]): [string, string] => [dir, [...names].sort().join(" ")])]);
}

/**
 * What tests wrote stays with the run that wrote it. A file that a printer no longer prints would lie in the next run's folder:
 * from 25 to 26 December 2026 such a `clippy.toml` kept a test green in CI that was red on every other machine. The cache cannot
 * leave the folder out by itself: `!src/target/tmp` names it, and `src/target` above it is taken whole.
 */
const withoutWritten = (root: string): void => rmSync(join(root, "src/target/tmp"), { recursive: true, force: true });

export function keep(tree: Tree, root = ROOT): void {
  withoutWritten(root);
  const sources: Sources = {};
  for (const [path, is] of contents(tree)) sources[path] = { is, since: statSync(join(root, path)).mtimeMs };
  writeFileSync(join(root, KEPT), JSON.stringify(sources));
}

/**
 * The test programs that cargo linked are nine tenths of what it leaves, and all of them are linked again after a change of a
 * crate under them, which is what most runs are about: restoring and saving them took 20 seconds of the longest job.
 */
export function withoutTests(root = ROOT): number {
  const built = join(root, "src/target/debug/build");
  let gone = 0;
  for (const crate of existsSync(built) ? readdirSync(built) : [])
    for (const unit of readdirSync(join(built, crate))) {
      const mark = join(built, crate, unit, "fingerprint");
      if (!existsSync(mark) || !readdirSync(mark).some((f) => /^test-/.test(f))) continue;
      rmSync(join(built, crate, unit), { recursive: true });
      gone++;
    }
  return gone;
}
/** It reads the texts of the whole repository, so most of its runs are after a change of those and of no crate. */
const RUNS_AS_BUILT = "rust-texts";

/** Gives what has not changed its date back; how many files and folders that were. */
export function reuse(tree: Tree, root = ROOT): number {
  withoutWritten(root); // of a cache that was saved before `keep` did
  const kept = join(root, KEPT);
  if (!existsSync(kept)) return 0;
  const before = JSON.parse(readFileSync(kept, "utf8")) as Sources;
  let same = 0;
  for (const [path, is] of contents(tree)) {
    const then = before[path];
    if (then?.is !== is) continue;
    utimesSync(join(root, path), new Date(then.since), new Date(then.since));
    same++;
  }
  return same;
}

if (import.meta.main) {
  const [command, job = ""] = process.argv.slice(2);
  const tree = new Tree();
  if (command === "key") {
    // A job is named by its legs, and which of them share it differs from run to run: those that build src/ count.
    const legs = job
      .split(" ")
      .map((name) => ({ leg: name.replace(/\.\d+of\d+$/, ""), first: !/\.\d+of/.test(name) || name.includes(".1of") }));
    const builds = legs.filter(({ leg }) => LEGS.find((l) => l.name === leg)?.tools.includes("target"));
    const prefix = `target-${builds.map((l) => l.leg).join("+") || job}-`;
    console.log(`prefix=${prefix}\nkey=${prefix}${tree.hash(SOURCES)}\nsave=${builds.every((l) => l.first)}`);
  } else if (command === "reuse") console.log(`${reuse(tree)} files and folders are as they were`);
  else if (command === "keep") {
    if (!job.split(" ").includes(RUNS_AS_BUILT)) console.log(`${withoutTests()} test programs are not kept`);
    keep(tree);
  } else {
    console.error("usage: bun scripts/gate/target.ts key <job> | reuse | keep <job>");
    process.exit(2);
  }
}
