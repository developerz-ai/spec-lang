// What a copy knows of itself. It lies in the copy's own .git, which nobody hands in, and not with the queue under the
// copy's name: a copy that somebody makes of a copy stands on what that one stood on then. Taken to stand on something
// newer, it would silently take back what others have landed in between.
import { existsSync } from "node:fs";
import { join } from "node:path";
import { readJson, writeJson } from "../lib/json.ts";
import { withoutGit } from "./git.ts";

/** `home`: the repository it is of; `base`: the commit it stands on; `sent`: what it handed in that has landed since. */
export type Copy = { home: string; name: string; base: string; sent?: string };

const file = (folder: string): string => join(folder, ".git/queue.json");

/** Nothing when the folder is no copy that bin/take made. */
export const readCopy = (folder: string): Copy | undefined => readJson<Copy>(file(folder));

/** The gate and other tools ask git for the files, so a copy is a repository, which serves nothing else. */
export function writeCopy(folder: string, copy: Copy): void {
  if (!existsSync(join(folder, ".git"))) {
    const { exitCode, stderr } = Bun.spawnSync(["git", "init", "-q", folder], { env: withoutGit() });
    if (exitCode !== 0) throw new Error(`git init in ${folder}: ${stderr.toString().trim()}`);
  }
  writeJson(file(folder), copy);
}
