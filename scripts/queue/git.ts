// Git for the queue: on the repository whose branch it lands on, with a folder and an index of their own for every call.
// Nothing here touches that repository's checkout, its index or its HEAD.
import { mkdirSync } from "node:fs";
import { dirname } from "node:path";

export type Answer = { ok: boolean; out: string; err: string };

/** Where git finds things is said call by call: what the caller's environment says would send it elsewhere. */
export function withoutGit(env: Record<string, string | undefined> = process.env): Record<string, string | undefined> {
  return Object.fromEntries(Object.entries(env).filter(([name]) => !name.startsWith("GIT_") || /^GIT_(AUTHOR|COMMITTER)_/.test(name)));
}

export class Git {
  constructor(private readonly dir: string) {}

  ask(args: string[], more: { cwd?: string; index?: string; input?: string } = {}): Answer {
    if (more.index) mkdirSync(dirname(more.index), { recursive: true });
    const env = { ...withoutGit(), ...(more.index ? { GIT_INDEX_FILE: more.index } : {}) };
    const place = more.cwd ? [`--work-tree=${more.cwd}`] : [];
    const r = Bun.spawnSync(["git", `--git-dir=${this.dir}`, ...place, ...args], {
      cwd: more.cwd ?? this.dir,
      env,
      stdin: Buffer.from(more.input ?? ""),
    });
    return { ok: r.exitCode === 0, out: r.stdout.toString(), err: r.stderr.toString().trim() };
  }

  /** The answer of a command that has no reason to fail. */
  run(args: string[], more: Parameters<Git["ask"]>[1] = {}): string {
    const { ok, out, err } = this.ask(args, more);
    if (!ok) throw new Error(`git ${args[0]}: ${err || out.trim()}`);
    return out.trim();
  }

  commit(tree: string, parent: string, message: string): string {
    return this.run(["commit-tree", tree, "-p", parent], { input: message });
  }

  /** A commit that only carries files to a merge and never lands: it needs no author, and a machine may know none. */
  carry(tree: string, parent: string, message: string): string {
    const author = ["-c", "user.name=queue", "-c", "user.email=queue@localhost"];
    return this.run([...author, "commit-tree", tree, "-p", parent], { input: message });
  }

  treeOf(commit: string): string {
    return this.run(["rev-parse", `${commit}^{tree}`]);
  }

  /** What a folder holds that git does not ignore, as a tree. */
  read(folder: string, index: string): string {
    this.run(["add", "-A", "."], { cwd: folder, index });
    return this.run(["write-tree"], { cwd: folder, index });
  }

  /** Makes what `read` saw in the folder into `tree`, and touches only the files that differ. */
  write(folder: string, index: string, tree: string): void {
    this.run(["read-tree", "--reset", "-u", tree], { cwd: folder, index });
  }

  /** Two commits merged, three ways; where they conflict the marks stand in the files of the tree. */
  merge(one: string, other: string, base?: string): { tree: string; conflicts: string[] } {
    const from = base ? [`--merge-base=${base}`] : [];
    const { ok, out, err } = this.ask(["merge-tree", "--write-tree", "--name-only", "--no-messages", ...from, one, other]);
    const [tree = "", ...conflicts] = out.trim().split("\n");
    if (!/^[0-9a-f]{40,}$/.test(tree)) throw new Error(`git merge-tree: ${err || out}`);
    return { tree, conflicts: ok ? [] : [...new Set(conflicts.filter(Boolean))] };
  }

  /** The files that differ between two commits. */
  changed(one: string, other: string): string[] {
    return this.run(["diff", "--name-only", one, other]).split("\n").filter(Boolean);
  }
}
