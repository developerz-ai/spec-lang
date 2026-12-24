// What the copy of an agent, a git worktree, knows of itself. It lies in the folder that git keeps for that worktree, which
// nobody hands in, and not with the queue under the copy's name: taken to stand on something newer than it does, a copy
// would silently take back what others have landed in between.
import { existsSync, readFileSync, realpathSync, statSync } from "node:fs";
import { join, resolve } from "node:path";
import { readJson, writeJson } from "../lib/json.ts";

/** `home`: the repository it is of; `base`: the commit it stands on; `sent`: what it handed in that has landed since. */
export type Copy = { home: string; name: string; base: string; sent?: string };

/**
 * The folder that git keeps for a worktree. Nothing where there is none, also in a folder that somebody copied from a
 * worktree: its link leads to the folder of that one, and both would write there what they stand on.
 */
export function gitFolder(folder: string): string | undefined {
  const link = join(folder, ".git");
  if (!statSync(link, { throwIfNoEntry: false })?.isFile()) return undefined;
  const [, to] = /^gitdir: (.+)$/m.exec(readFileSync(link, "utf8")) ?? [];
  if (to === undefined) return undefined;
  const at = resolve(folder, to);
  const back = join(at, "gitdir");
  if (!existsSync(back)) return undefined;
  const from = resolve(at, readFileSync(back, "utf8").trim());
  return existsSync(from) && realpathSync(from) === realpathSync(link) ? at : undefined;
}

/** Nothing when the folder is no worktree that bin/take made. */
export function readCopy(folder: string): Copy | undefined {
  const at = gitFolder(folder);
  return at === undefined ? undefined : readJson<Copy>(join(at, "queue.json"));
}

export function writeCopy(folder: string, copy: Copy): void {
  const at = gitFolder(folder);
  if (at === undefined) throw new Error(`${folder} is no worktree`);
  writeJson(join(at, "queue.json"), copy);
}
