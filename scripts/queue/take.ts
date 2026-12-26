// A worktree of the repository for one agent, and up to date. Usage: bin/take --help
import { existsSync } from "node:fs";
import { join, relative, resolve } from "node:path";
import { makeRoom } from "../lib/disk.ts";
import { ROOT } from "../lib/files.ts";
import { untilBuilt } from "./builds.ts";
import { home } from "./home.ts";

const HELP = `Usage: bin/take <name> [folder]   in the repository: makes a git worktree, .claude/worktrees/<name>/ or the folder, or
                                  brings it up to date, wherever it lies
       bin/take [--now]           in that worktree: brings it up to date

It stands on the head of the queue's branch (git config queue.branch, else \`queue\`), and on no branch of its own: what
\`git status\` and \`git diff\` say there is what you have changed. Up to date means merged, three ways, with what others have
landed since: where both changed the same lines the files hold both, marked, and are listed. Done with it: bin/take there
once more, then \`git worktree remove .claude/worktrees/<name>\`, which now refuses while something has not landed. Without
the first it takes along what was committed there and has not.

While cargo builds or tests in that worktree it waits, for a program made of the files of two moments is neither; an editor's
own checks hold nothing up. --now takes at once. It sees that on Linux.

Exit 0 when it is up to date, 1 when files are left to be solved, 2 on usage.`;

export async function take(root = ROOT, given = process.argv.slice(2)): Promise<number> {
  const args = given.filter((arg) => arg !== "--now");
  if (args.includes("--help") || args.includes("-h")) {
    console.log(HELP);
    return 0;
  }
  const { queue, folder, copy } = home(root);
  const [name = copy, elsewhere, ...more] = args;
  if (
    name === undefined ||
    more.length > 0 ||
    (elsewhere !== undefined && copy !== undefined) ||
    !/^[A-Za-z0-9][\w.-]*$/.test(name) ||
    (copy !== undefined && name !== copy)
  ) {
    console.error(HELP);
    return 2;
  }
  const known = queue.folder(name);
  // In a worktree of ours it is this one.
  const at = copy !== undefined ? root : elsewhere === undefined ? (known ?? join(folder, ".claude/worktrees", name)) : resolve(elsewhere);
  if (copy === undefined && known !== undefined && at !== known) throw new Error(`the worktree ${name} lies in ${known}`);
  const fresh = !existsSync(at);
  if (fresh) makeRoom();
  const back = queue.back(name);
  if (back) console.log(back);
  if (!fresh && args.length === given.length) await untilBuilt(at);
  const conflicts = queue.take(name, at, folder);
  console.log(`${fresh ? "made" : "up to date"}: ${relative(process.cwd(), at) || "."}, on ${queue.head().slice(0, 9)} of ${queue.branch}`);
  if (conflicts.length === 0) return 0;
  console.log(`CONFLICTS, marked in these files:\n  ${conflicts.join("\n  ")}`);
  return 1;
}

if (import.meta.main) {
  try {
    process.exit(await take());
  } catch (e) {
    console.error(`bin/take: ${(e as Error).message}`);
    process.exit(1);
  }
}
