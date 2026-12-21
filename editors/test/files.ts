// What the tests read: every spec-lang text of this repository, tracked or new, and the extension's own files.
import { readFileSync, statSync } from "node:fs";
import { join } from "node:path";

export const ROOT = join(import.meta.dir, "../..");
export const EDITORS = join(import.meta.dir, "..");
export const EXTENSION = join(EDITORS, "vscode");

/** A spec-lang text and where it stands: a file, or a fence of a Markdown file with the line it starts on. */
export type Source = { name: string; text: string };

const FENCE = /^```slg\n(.*?)^```/gms;

function repositoryFiles(suffix: string): string[] {
  const git = Bun.spawnSync(["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard", `*${suffix}`], { cwd: ROOT });
  if (git.exitCode !== 0) throw new Error(`git ls-files failed: ${git.stderr.toString().trim()}`);
  const names = new Set(git.stdout.toString().split("\0").filter(Boolean));
  return [...names].filter((f) => statSync(join(ROOT, f), { throwIfNoEntry: false })?.isFile()).sort();
}

export const read = (file: string): string => readFileSync(join(ROOT, file), "utf8");

export function programs(): Source[] {
  return repositoryFiles(".slg").map((name) => ({ name, text: read(name) }));
}

export function fencesOf(file: string): Source[] {
  const text = read(file);
  return [...text.matchAll(FENCE)].map((m) => ({
    name: `${file}:${text.slice(0, m.index).split("\n").length + 1}`,
    text: m[1] as string,
  }));
}

export function fences(): Source[] {
  return repositoryFiles(".md").flatMap(fencesOf);
}

export function json<T>(path: string): T {
  return JSON.parse(readFileSync(path, "utf8")) as T;
}
