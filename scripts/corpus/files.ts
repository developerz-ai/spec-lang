// Printed projects as directories: their files, their hash, and a copy that a target's own build keeps incremental.
import {
  copyFileSync,
  existsSync,
  lstatSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  renameSync,
  rmSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { dirname, join, relative } from "node:path";

/** Directories a printed project builds into. */
const BUILD_OUTPUT = new Set(["target", "build", "node_modules"]);

export function filesUnder(dir: string, skip: ReadonlySet<string> = new Set(), base = dir): string[] {
  if (!existsSync(dir)) return [];
  return readdirSync(dir, { withFileTypes: true }).flatMap((e) => {
    if (e.isDirectory()) return skip.has(e.name) ? [] : filesUnder(join(dir, e.name), skip, base);
    return [relative(base, join(dir, e.name))];
  });
}

/** Remove the directories of `dir` that are not `kept`. A project is every directory with its files, so one left empty
 * would be a project without a manifest, and cargo refuses the whole workspace for it. */
function prune(dir: string, kept: ReadonlySet<string>, base = dir): void {
  for (const e of readdirSync(dir, { withFileTypes: true })) {
    if (!e.isDirectory() || BUILD_OUTPUT.has(e.name)) continue;
    const path = join(dir, e.name);
    if (kept.has(relative(base, path))) prune(path, kept, base);
    else rmSync(path, { recursive: true });
  }
}

/** Every directory above `file`, itself left out. */
function above(file: string): string[] {
  const dir = dirname(file);
  return dir === "." ? [] : [dir, ...above(dir)];
}

/** Make `to` hold these files of `from`, and otherwise only what was built there; a file that is the same stays. */
export function sync(from: string, files: string[], to: string): void {
  mkdirSync(to, { recursive: true });
  prune(to, new Set(files.flatMap(above)));
  const wanted = new Set(files);
  for (const f of filesUnder(to, BUILD_OUTPUT)) if (!wanted.has(f)) rmSync(join(to, f));
  for (const f of files) {
    const a = join(from, f);
    const b = join(to, f);
    if (existsSync(b) && readFileSync(a).equals(readFileSync(b)) && statSync(a).mode === statSync(b).mode) continue;
    mkdirSync(dirname(b), { recursive: true });
    copyFileSync(a, b);
  }
}

/** The hash of these files under `dir`, names and bytes, and of `salt`. */
export function filesHash(dir: string, files: string[], salt: string): string {
  const h = new Bun.CryptoHasher("sha256").update(salt);
  for (const f of [...files].sort()) h.update(`\0${f}\0`).update(readFileSync(join(dir, f)));
  return h.digest("hex").slice(0, 24);
}

/** Write a file that another process may read: it sees all of it or none. */
export function keep(path: string, text: string): void {
  mkdirSync(dirname(path), { recursive: true });
  const partial = `${path}.${process.pid}`;
  writeFileSync(partial, text);
  renameSync(partial, path);
}

/** The files in the folder of an app that others than their owner may open. */
export function openToOthers(dir: string): string[] {
  const modes = readdirSync(dir).map((name) => ({ name, mode: lstatSync(join(dir, name)).mode & 0o777 }));
  return modes.filter(({ mode }) => (mode & 0o077) !== 0).map(({ name, mode }) => `${name} has the mode ${mode.toString(8)}`);
}
