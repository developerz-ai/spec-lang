// Git for the queue: on the repository whose branch it lands on, with a folder and an index of their own for every call.
// Nothing here touches that repository's checkout, its index or its HEAD.
import { existsSync, mkdirSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, dirname, join } from "node:path";

export type Answer = { ok: boolean; code: number | null; out: string; err: string };

/** Where git finds things is said call by call: what the caller's environment says would send it elsewhere. */
export function withoutGit(env: Record<string, string | undefined> = process.env): Record<string, string | undefined> {
  return Object.fromEntries(Object.entries(env).filter(([name]) => !name.startsWith("GIT_") || /^GIT_(AUTHOR|COMMITTER)_/.test(name)));
}

/** Makes a folder a repository, if it is none. */
export function makeRepository(folder: string): void {
  if (existsSync(join(folder, ".git"))) return;
  // Said where: the folder this process was started in may be gone by now.
  const { exitCode, stderr } = Bun.spawnSync(["git", "init", "-q"], { cwd: folder, env: withoutGit() });
  if (exitCode !== 0) throw new Error(`git init in ${folder}: ${stderr.toString().trim()}`);
}

const ATTRIBUTES = join(import.meta.dir, "attributes");
/** Tables are merged by their rows (rows.ts). Said at every call, so that no repository has to be set up for it. */
const ROWS = [
  ["core.attributesFile", ATTRIBUTES],
  ["merge.rows.name", "tables, by their rows"],
  ["merge.rows.driver", `'${process.execPath}' '${join(import.meta.dir, "rows.ts")}' %O %A %B %P`],
].flatMap(([name, value]) => ["-c", `${name}=${value}`]);

export class Git {
  constructor(private readonly dir: string) {}

  ask(args: string[], more: { cwd?: string; index?: string; input?: string } = {}): Answer {
    if (more.index) mkdirSync(dirname(more.index), { recursive: true });
    const env = { ...withoutGit(), ...(more.index ? { GIT_INDEX_FILE: more.index } : {}) };
    const place = more.cwd ? [`--work-tree=${more.cwd}`] : [];
    const r = Bun.spawnSync(["git", `--git-dir=${this.dir}`, ...ROWS, ...place, ...args], {
      cwd: more.cwd ?? this.dir,
      env,
      stdin: Buffer.from(more.input ?? ""),
    });
    return { ok: r.exitCode === 0, code: r.exitCode, out: r.stdout.toString(), err: r.stderr.toString().trim() };
  }

  /**
   * In a folder of its own, gone afterwards: for a driver git writes the three sides of a file, `.merge_file_*`, into the
   * folder it runs in, and one that is killed leaves them there.
   */
  private apart(args: string[]): Answer {
    const cwd = mkdtempSync(join(tmpdir(), "merge-"));
    try {
      return this.ask(args, { cwd });
    } finally {
      rmSync(cwd, { recursive: true, force: true });
    }
  }

  /** The answer of a command that has no reason to fail. */
  run(args: string[], more: Parameters<Git["ask"]>[1] = {}): string {
    const { ok, out, err } = this.ask(args, more);
    if (!ok) throw new Error(`git ${args[0]}: ${err || out.trim()}`);
    return out.trim();
  }

  /** Makes the folder a worktree with the files of a commit, on no branch: git lets nobody else have one that is checked out. */
  worktree(folder: string, commit: string): void {
    // Forced: a worktree whose folder somebody deleted is still on git's list.
    this.run(["worktree", "add", "--quiet", "--force", "--detach", folder, commit]);
  }

  /** Puts a worktree on a commit and leaves its files alone: what `git status` says there is what its agent has changed. */
  stand(folder: string, commit: string): void {
    for (let left = 20; ; left--) {
      const r = Bun.spawnSync(["git", "reset", "--quiet", "--mixed", commit], { cwd: folder, env: withoutGit() });
      if (r.exitCode === 0) return;
      const err = r.stderr.toString().trim();
      if (left === 0 || !err.includes("index.lock")) throw new Error(`git reset in ${folder}: ${err}`);
      Bun.sleepSync(100); // its agent asks git something at this moment
    }
  }

  /** The commit a worktree stands on. */
  at(folder: string): string {
    const r = Bun.spawnSync(["git", "rev-parse", "HEAD"], { cwd: folder, env: withoutGit() });
    if (r.exitCode !== 0) throw new Error(`git rev-parse in ${folder}: ${r.stderr.toString().trim()}`);
    return r.stdout.toString().trim();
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

  /** `tree` with these files as the folder holds them; one that is not there any more is not in it either. */
  mended(tree: string, folder: string, index: string, files: string[]): string {
    this.run(["read-tree", tree], { cwd: folder, index });
    this.run(["update-index", "--add", "--remove", "-z", "--stdin"], { cwd: folder, index, input: files.map((f) => `${f}\0`).join("") });
    return this.run(["write-tree"], { cwd: folder, index });
  }

  /** Makes what `read` saw in the folder into `tree`, and touches only the files that differ. */
  write(folder: string, index: string, tree: string): void {
    this.run(["read-tree", "--reset", "-u", tree], { cwd: folder, index });
  }

  /** Folders of `within` that hold nothing of the tree, only what git ignores: something built there keeps them alive. */
  leftOver(folder: string, index: string, within: string): string[] {
    const known = new Set<string>();
    for (const file of this.run(["ls-files", "-z", within], { cwd: folder, index }).split("\0"))
      for (let dir = dirname(file); dir !== "." && !known.has(dir); dir = dirname(dir)) known.add(dir);
    const ignored = this.run(["ls-files", "-z", "--others", "--ignored", "--exclude-standard", "--directory", within], {
      cwd: folder,
      index,
    });
    const top = (path: string): string | undefined => {
      const parent = dirname(path);
      if (parent === "." || known.has(parent)) return undefined;
      return top(parent) ?? parent;
    };
    return [
      ...new Set(
        ignored
          .split("\0")
          .filter(Boolean)
          .flatMap((path) => top(path.replace(/\/$/, "")) ?? []),
      ),
    ];
  }

  /**
   * Two commits merged, three ways; where they conflict the marks stand in the files of the tree. A merge that could not be
   * done is no conflict, and nobody is told of one: it throws, which ends a run and leaves the others that wait where they are.
   */
  merge(one: string, other: string, base?: string): { tree: string; conflicts: string[] } {
    const from = base ? [`--merge-base=${base}`] : [];
    // Git says nothing when they are missing, and calls each new row of a table a conflict.
    if (!existsSync(ATTRIBUTES)) throw new Error(`${import.meta.dir}, which this runs from, is gone`);
    const { ok, code, out, err } = this.apart(["merge-tree", "--write-tree", "--name-only", "--no-messages", ...from, one, other]);
    const [tree = "", ...conflicts] = out.trim().split("\n");
    if (!/^[0-9a-f]{40,}$/.test(tree) || (code !== 0 && (code !== 1 || conflicts.length === 0)))
      throw new Error(`git merge-tree ended with ${code}: ${err || out}`);
    return { tree, conflicts: ok ? [] : [...new Set(conflicts.filter(Boolean))] };
  }

  /**
   * The files that a commit sets back to exactly what they were before one of the last commits changed them, and which one
   * did. Not those it takes away, nor a program's `refused`: a line or two, which come and go.
   */
  undone(commit: string): { file: string; by: string }[] {
    const log = this.run(["log", "-150", "--raw", "--no-abbrev", "--no-renames", "--format=@%h %s", commit]);
    const [own = "", ...earlier] = log.split(/^@/m).slice(1);
    const changes = (entry: string) =>
      [...entry.matchAll(/^:\S+ \S+ (\S+) (\S+) \S+\t(.+)$/gm)].map(([, old, now, file]) => ({ old, now, file }));
    const set = new Map(changes(own).map(({ now, file }) => [file as string, now as string]));
    for (const [file, now] of set) if (/^0+$/.test(now) || basename(file) === "refused") set.delete(file);
    const undone = new Map<string, string>();
    for (const entry of earlier)
      for (const { old, file = "" } of changes(entry))
        if (old === set.get(file) && !undone.has(file)) undone.set(file, entry.split("\n")[0] as string);
    return [...undone].map(([file, by]) => ({ file, by }));
  }

  /** How many files a commit no longer has, not counting those it has under another name. */
  gone(one: string, other: string): number {
    return this.run(["diff", "--name-only", "--find-renames", "--diff-filter=D", one, other]).split("\n").filter(Boolean).length;
  }

  /** The files that differ between two commits. */
  changed(one: string, other: string): string[] {
    return this.run(["diff", "--name-only", one, other]).split("\n").filter(Boolean);
  }
}
