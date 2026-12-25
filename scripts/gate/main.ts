// What stands as on `main` of origin, where CI has asked every leg: `bin/check` without a name asks only for what is not. So a
// fresh clone owes the legs of what is changed in it, and not an hour for what everybody has.
import { ROOT } from "../lib/files.ts";
import { matching, reads } from "./inputs.ts";
import type { Leg } from "./legs.ts";

const MAIN = "origin/main";
/** Where the rows of the table come from: after a change here a leg may ask other things than it does on main. */
const TABLE = ["scripts/gate/{legs,crates,sources,main}.ts", "scripts/corpus/refused.ts", "scripts/lib/pocs.ts", "pocs/*/poc.json"];

/** The files that differ from the commit this work left main at, new ones and those that are gone too; nothing without a main. */
export function changedSince(root = ROOT, main = MAIN): string[] | undefined {
  const git = (...args: string[]) => {
    const { exitCode, stdout } = Bun.spawnSync(["git", ...args], { cwd: root, stderr: "ignore" });
    return exitCode === 0 ? stdout.toString() : undefined;
  };
  const base = git("merge-base", "HEAD", main)?.trim();
  if (!base) return undefined;
  const changed = git("diff", "--name-only", "--no-renames", "-z", base);
  const fresh = git("ls-files", "--others", "--exclude-standard", "-z");
  return changed === undefined || fresh === undefined ? undefined : `${changed}${fresh}`.split("\0").filter(Boolean);
}

/** What a leg reads of what was changed: nothing, and it stands as on main. Unknown without a main, or when the table was changed. */
export function sinceMain(changed: string[] | undefined): (leg: Leg) => string[] | undefined {
  if (changed === undefined || matching(TABLE, changed).length > 0) return () => undefined;
  return (leg) => matching(reads(leg), changed);
}
