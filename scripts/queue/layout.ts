// The programs that a worktree hands in, those in a page of libs/ too, in the one layout: a hook puts a file there that an editor's tool saves, and one
// written by a shell command it never sees. The queue mends a layout as well, but by then a test that edits programs is red.
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { LAID_OUT, saved } from "../claude/saved.ts";

/** Lays out the programs among `paths` and says which were not. What it cannot, for want of a binary, the queue does. */
export function layOut(folder: string, paths: string[]): string[] {
  return paths.filter((path) => {
    const file = join(folder, path);
    if (!LAID_OUT.test(path) || !existsSync(file)) return false;
    const before = readFileSync(file, "utf8");
    saved(folder, path);
    return readFileSync(file, "utf8") !== before;
  });
}
