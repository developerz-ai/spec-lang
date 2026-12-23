// A copy of the repository for one agent, and up to date. Usage: bin/take --help
import { existsSync } from "node:fs";
import { join, relative, resolve } from "node:path";
import { ROOT } from "../lib/files.ts";
import { home } from "./home.ts";

const HELP = `Usage: bin/take <name> [folder]   in the repository: makes the copy, in tmp/copies/<name>/ or in the folder, or brings it
                                  up to date, wherever it lies
       bin/take                   in a copy: brings that copy up to date

A copy stands on the branch of the queue (git config queue.branch, else \`queue\`). Up to date means merged, three ways,
with what others have landed since: where both changed the same lines the files hold both, marked, and are listed.

Exit 0 when the copy is up to date, 1 when files are left to be solved, 2 on usage.`;

export function take(root = ROOT, args = process.argv.slice(2)): number {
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
  // In a copy it is this one, also when that is a copy somebody made of the one the queue knows.
  const at = copy !== undefined ? root : elsewhere === undefined ? (known ?? join(folder, "tmp/copies", name)) : resolve(elsewhere);
  if (copy === undefined && known !== undefined && at !== known) throw new Error(`the copy ${name} lies in ${known}`);
  const fresh = !existsSync(at);
  const conflicts = queue.take(name, at, folder);
  console.log(`${fresh ? "made" : "up to date"}: ${relative(process.cwd(), at) || "."}, on ${queue.head().slice(0, 9)} of ${queue.branch}`);
  if (conflicts.length === 0) return 0;
  console.log(`CONFLICTS, marked in these files:\n  ${conflicts.join("\n  ")}`);
  return 1;
}

if (import.meta.main) {
  try {
    process.exit(take());
  } catch (e) {
    console.error(`bin/take: ${(e as Error).message}`);
    process.exit(1);
  }
}
