// The files of the repository: tracked or new, never build output or dependencies.
import { readdirSync, statSync } from "node:fs";
import { join, relative } from "node:path";

export const ROOT = join(import.meta.dir, "../..");
const SKIP = new Set([".git", "node_modules", "target", "build", "dist", "vendor", ".bundle", ".codegraph", "tmp", "worktrees"]);

/** Every tracked or new file that is not ignored, sorted by path; a deleted one is left out. */
export function treeFiles(root = ROOT): string[] {
  const git = Bun.spawnSync(["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard"], { cwd: root });
  if (git.exitCode !== 0) throw new Error(`git ls-files failed: ${git.stderr.toString().trim()}`);
  const names = new Set(git.stdout.toString().split("\0").filter(Boolean));
  return [...names].filter((f) => statSync(join(root, f), { throwIfNoEntry: false })?.isFile()).sort();
}

/** The Markdown files a docs gate reads. */
export function markdownFiles(dir = ROOT): string[] {
  return readdirSync(dir)
    .sort()
    .flatMap((name) => {
      if (SKIP.has(name)) return [];
      const p = join(dir, name);
      if (statSync(p).isDirectory()) return markdownFiles(p);
      return name.endsWith(".md") ? [relative(ROOT, p)] : [];
    });
}
