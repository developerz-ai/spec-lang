// Which repository, branch and copy a call of bin/take or bin/land is about, from the folder its script lies in.
import { join } from "node:path";
import { gitFolder, readCopy } from "./copy.ts";
import { Git, withoutGit } from "./git.ts";
import { Queue } from "./queue.ts";
import { Remote } from "./remote.ts";

function git(folder: string, ...args: string[]): string | undefined {
  const r = Bun.spawnSync(["git", ...args], { cwd: folder, env: withoutGit() });
  return r.exitCode === 0 ? r.stdout.toString().trim() : undefined;
}

/** `trailer`: what every commit of the queue ends with (git config queue.trailer). */
export type Home = { queue: Queue; git: Git; folder: string; copy?: string; trailer?: string };

/** `root` is a copy or the repository itself. */
export function home(root: string): Home {
  const own = readCopy(root);
  if (own === undefined && gitFolder(root) !== undefined)
    throw new Error(
      "this worktree is not one of bin/take, and the queue does not know what it stands on: bin/take <name>, in the repository",
    );
  const folder = own?.home ?? root;
  const dir = git(folder, "rev-parse", "--path-format=absolute", "--git-common-dir");
  if (dir === undefined) throw new Error(`${folder} is no git repository`);
  const branch = git(folder, "config", "queue.branch") ?? "queue";
  const g = new Git(dir);
  if (!g.ask(["rev-parse", "--verify", "--quiet", `refs/heads/${branch}`]).ok) {
    const start = git(folder, "rev-parse", "HEAD");
    if (start === undefined) throw new Error("this folder has no commit: bin/take <name> makes a worktree of a repository that has one");
    g.run(["branch", branch, start]);
    console.log(`the queue lands on the new branch ${branch}, which starts at ${start.slice(0, 9)}`);
  }
  const checkedOut = g.run(["worktree", "list", "--porcelain"]).split("\n").includes(`branch refs/heads/${branch}`);
  if (checkedOut) throw new Error(`${branch} is checked out, and a landing would move it under that checkout: git switch another branch`);
  const state = join(folder, "tmp/queue");
  const where = git(folder, "config", "queue.where") ?? "here";
  if (where !== "here" && where !== "github") throw new Error(`queue.where is ${where}, and may be here or github`);
  return {
    queue: new Queue(g, state, branch, where === "github" ? new Remote(folder, state) : undefined),
    git: g,
    folder,
    copy: own?.name,
    trailer: git(folder, "config", "queue.trailer"),
  };
}
