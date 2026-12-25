// Makes this commit the one of a version: writes it into src/Cargo.toml and wherever else it has to stand, the date into
// CHANGELOG.md, what the release promises into promised.json, and what a project of it has on its disk into src/kept/. For the
// last two it builds the toolchain. Usage: bun scripts/release/bump.ts <version>
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { matching, Tree } from "../gate/inputs.ts";
import { toolchain } from "../gate/toolchain.ts";
import { ROOT, treeFiles } from "../lib/files.ts";
import { promises } from "./ask.ts";
import { CHANGELOG } from "./changelog.ts";
import { keep } from "./keep.ts";
import { gone, write } from "./promised.ts";
import { added, promised } from "./promises.ts";

/** The manifests of the editors, each with a version of its own field: their shops read nothing else. */
const MANIFESTS = ["editors/*/{package.json,tree-sitter.json,extension.toml}"];

const FIELD = /^(\s*(?:"version": |version = )")(\d+\.\d+\.\d+)(")/m;

/** Every file that repeats the version, and what it says. */
export function repeated(): { file: string; version: string }[] {
  return matching(MANIFESTS, treeFiles()).flatMap((file) => {
    const version = FIELD.exec(readFileSync(join(ROOT, file), "utf8"))?.[2];
    return version ? [{ file, version }] : [];
  });
}

/** The versions of the toolchain's own crates in the lock file. */
export function locked(lock: string): string[] {
  return [...lock.matchAll(/^name = "spec-lang-[a-z-]+"\nversion = "([^"]+)"/gm)].map(([, version = ""]) => version);
}

if (import.meta.main) {
  const [to = ""] = process.argv.slice(2);
  if (!/^\d+\.\d+\.\d+$/.test(to)) {
    console.error("usage: bun scripts/release/bump.ts <version>, as 1.2.3");
    process.exit(2);
  }
  const edit = (file: string, change: (text: string) => string) => {
    const path = join(ROOT, file);
    const text = readFileSync(path, "utf8");
    const now = change(text);
    if (now === text) return;
    writeFileSync(path, now);
    console.log(file);
  };
  edit("src/Cargo.toml", (text) => text.replace(/^version = ".*"$/m, `version = "${to}"`));
  edit("src/Cargo.lock", (text) => text.replace(/^(name = "spec-lang-[a-z-]+"\nversion = ")[^"]+/gm, `$1${to}`));
  for (const { file } of repeated()) edit(file, (text) => text.replace(FIELD, `$1${to}$3`));
  const today = new Date().toISOString().slice(0, 10);
  edit("CHANGELOG.md", (text) => text.replace(`## [${to}] - unreleased`, `## [${to}] - ${today}`));
  if (!readFileSync(CHANGELOG, "utf8").includes(`## [${to}] - 2`)) {
    console.error(`CHANGELOG.md has no section "## [${to}] - unreleased": write what has changed, then run this again`);
    process.exit(1);
  }
  const binary = await toolchain(new Tree());
  const then = promised();
  const { now } = await promises(binary, to);
  const lost = then === undefined ? [] : gone(then, now);
  if (lost.length > 0) {
    console.error(`${then?.version} promised this for its whole major version (docs/STABILITY.md):\n${lost.join("\n")}`);
    process.exit(1);
  }
  write(now);
  console.log("scripts/release/promised.json");
  console.log(keep(binary, to));
  const comes = then === undefined ? [] : added(then, now);
  if (comes.length > 0) console.log(`new since ${then?.version}, for CHANGELOG.md:\n  ${comes.join("\n  ")}`);
}
