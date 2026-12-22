// Which repository, branch and copy a call of bin/take or bin/land is about, from the folder its script lies in.
import { existsSync } from "node:fs";
import { join } from "node:path";
import { Git, withoutGit } from "./git.ts";
import { Queue } from "./queue.ts";

/** What a copy's own repository, which only serves tools that ask git for files, says of it: where it came from, its name. */
const [HOME, NAME] = ["queue.home", "queue.name"];

/** Whether the folder is a copy that bin/take made. */
export const isCopy = (folder: string): boolean => git(folder, "config", "--local", HOME) !== undefined;

function git(folder: string, ...args: string[]): string | undefined {
  const r = Bun.spawnSync(["git", ...args], { cwd: folder, env: withoutGit() });
  return r.exitCode === 0 ? r.stdout.toString().trim() : undefined;
}

/** `trailer`: what every commit of the queue ends with (git config queue.trailer). */
export type Home = { queue: Queue; git: Git; folder: string; copy?: string; trailer?: string };

/** `root` is a copy or the repository itself. */
export function home(root: string): Home {
  const from = git(root, "config", "--local", HOME);
  const folder = from ?? root;
  const dir = git(folder, "rev-parse", "--path-format=absolute", "--git-common-dir");
  if (dir === undefined) throw new Error(`${folder} is no git repository`);
  const branch = git(folder, "config", "queue.branch") ?? "queue";
  const g = new Git(dir);
  if (!g.ask(["rev-parse", "--verify", "--quiet", `refs/heads/${branch}`]).ok) {
    g.run(["branch", branch, git(folder, "rev-parse", "HEAD") ?? "HEAD"]);
    console.log(`the queue lands on the new branch ${branch}, which starts at ${git(folder, "rev-parse", "--short", "HEAD")}`);
  }
  const checkedOut = g.run(["worktree", "list", "--porcelain"]).split("\n").includes(`branch refs/heads/${branch}`);
  if (checkedOut) throw new Error(`${branch} is checked out, and a landing would move it under that checkout: git switch another branch`);
  return {
    queue: new Queue(g, join(folder, "tmp/queue"), branch),
    git: g,
    folder,
    copy: from ? git(root, "config", "--local", NAME) : undefined,
    trailer: git(folder, "config", "queue.trailer"),
  };
}

/** Marks a folder as the copy of that name, and gives it a repository, because the gate and other tools ask git for the files. */
export function mark(folder: string, of: string, name: string): void {
  if (!existsSync(join(folder, ".git")) && git(folder, "init", "-q", ".") === undefined) throw new Error(`git init failed in ${folder}`);
  for (const [key, value] of [
    [HOME, of],
    [NAME, name],
  ] as const)
    if (git(folder, "config", "--local", key, value) === undefined) throw new Error(`git config failed in ${folder}`);
}
