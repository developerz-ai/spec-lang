// The git side of a try: the files as one commit on what is published already, scanned, on a branch under try/.
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { privateIn } from "../docs/private.ts";

/** So long one command may take: with no way to the remote a push waits for ever. */
const ANSWER_MS = 5 * 60_000;
/** No run of GitHub lasts longer, with its time in line. */
const A_DAY = 24 * 60 * 60;
/** Who makes the commit of a try, and what it begins with: by both it is known as one. */
const NOBODY = { NAME: "try", EMAIL: "try@localhost" };
const told = (ref: string): string => `${ref.replace("refs/heads/", "")}: not landed, deleted when its run ends`;

export class Git {
  constructor(private readonly dir: string) {}
  private spawn(args: string[], more: Record<string, string | undefined> = {}) {
    return Bun.spawnSync(["git", ...args], { cwd: this.dir, env: { ...process.env, ...more }, timeout: ANSWER_MS });
  }
  ok(...args: string[]): boolean {
    return this.spawn(args).exitCode === 0;
  }
  bytes(args: string[], more?: Record<string, string | undefined>): Buffer {
    const r = this.spawn(args, more);
    const why = r.exitedDueToTimeout ? `timed out after ${ANSWER_MS / 60_000} minutes` : r.stderr.toString().trim();
    if (r.exitCode !== 0) throw new Error(`git ${args[0]}: ${why}`);
    return r.stdout;
  }
  run(...args: string[]): string {
    return this.bytes(args).toString().trim();
  }

  /** The folder that all worktrees of the repository share, and what the processes of this machine tell each other there. */
  common(...path: string[]): string {
    return join(this.run("rev-parse", "--path-format=absolute", "--git-common-dir"), ...path);
  }

  /** The files as they stand, without what is ignored, as a tree; the index stays as it is. */
  standing(): string {
    const dir = mkdtempSync(join(tmpdir(), "try-"));
    try {
      const index = join(dir, "index");
      this.bytes(["read-tree", "HEAD"], { GIT_INDEX_FILE: index });
      this.bytes(["add", "-A", ":/"], { GIT_INDEX_FILE: index });
      return this.bytes(["write-tree"], { GIT_INDEX_FILE: index }).toString().trim();
    } finally {
      rmSync(dir, { recursive: true });
    }
  }

  /** What GitHub calls the repository of `origin`: `owner/name`. gh runs in this folder, which may be no checkout of it. */
  github(): string | undefined {
    // As it is written and as git rewrites it.
    const urls = [this.run("config", "remote.origin.url"), this.run("remote", "get-url", "origin")];
    return urls.flatMap((url) => /github\.com[:/](.+?)(?:\.git)?$/.exec(url)?.[1] ?? [])[0];
  }

  /** The published branch that a commit has least on top of, and where that stands. */
  nearest(commit: string): { branch: string; at: string } {
    const all = this.run("ls-remote", "--heads", "origin")
      .split("\n")
      .map((line) => line.split("\trefs/heads/") as [string, string])
      .filter(([at, branch]) => branch && !branch.startsWith("try/") && this.ok("cat-file", "-e", `${at}^{commit}`))
      .map(([at, branch]) => ({ branch, at, ahead: Number(this.run("rev-list", "--count", `${at}..${commit}`)) }));
    const [nearest] = all.sort((a, b) => a.ahead - b.ahead);
    if (nearest === undefined) throw new Error("no branch of origin is known here: git fetch");
    return nearest;
  }

  /** The files of a commit, on what is published already: no commit of this machine is published with it, nor who works at it. */
  onto(published: string, tree: string, ref: string): string {
    // No two are one commit, though they have the same files and begin in the same second: by it a try knows its run and its branch.
    const message = `${told(ref)}\n\n${crypto.randomUUID()}`;
    // Said in the environment, which goes before every setting; and made now, for by its age it is taken away.
    const nobody = ["AUTHOR", "COMMITTER"].flatMap((who) => [
      [`GIT_${who}_NAME`, NOBODY.NAME],
      [`GIT_${who}_EMAIL`, NOBODY.EMAIL],
      [`GIT_${who}_DATE`, undefined],
    ]);
    return this.bytes(["commit-tree", tree, "-p", published, "-m", message], Object.fromEntries(nobody)).toString().trim();
  }

  /** Takes a branch away that stands at `sha`; false when it does not any more, or cannot be reached. */
  away(ref: string, sha: string): boolean {
    return this.ok("push", "--quiet", `--force-with-lease=${ref}:${sha}`, "origin", `:${ref}`);
  }

  /**
   * Takes away what tries of this repository have left behind that were ended by force, and names it: files stay public there.
   * A branch that somebody made by hand under that name holds work, and is left alone.
   */
  leftBehind(): string[] {
    const isOld = (sha: string, ref: string): boolean => {
      const [at, who, what] = this.run("show", "-s", "--format=%ct%n%an <%ae>%n%s", sha).split("\n");
      return Number(at) < Date.now() / 1000 - A_DAY && who === `${NOBODY.NAME} <${NOBODY.EMAIL}>` && what === told(ref);
    };
    return this.run("ls-remote", "origin", "refs/heads/try/*")
      .split("\n")
      .filter(Boolean)
      .map((line) => line.split("\t") as [string, string])
      .filter(([sha, ref]) => this.ok("cat-file", "-e", `${sha}^{commit}`) && isOld(sha, ref) && this.away(ref, sha))
      .map(([, ref]) => ref.replace("refs/heads/", ""));
  }
}

/** The only place that names a branch to push to, or one to delete that nobody has listed under try/: nothing else can come out of it. */
export function tryRef(name: string): string {
  if (!/^[A-Za-z0-9][\w.-]*$/.test(name) || name.includes("..") || /\.(lock)?$/.test(name))
    throw new Error(`--name ${name}: letters, digits, \`-\`, \`_\` and \`.\``);
  return `refs/heads/try/${name}`;
}

const hitsIn = (git: Git, commit: string, file: string): string[] => privateIn(file, git.bytes(["cat-file", "blob", `${commit}:${file}`]));

const changed = (git: Git, one: string, other: string): string[] =>
  git.bytes(["diff", "--name-only", "-z", "--no-renames", "--diff-filter=d", one, other]).toString().split("\0").filter(Boolean);

/** What the published commit does not have yet, scanned; a line for each place that must not be published. */
export const scan = (git: Git, published: string, commit: string): string[] =>
  changed(git, published, commit).flatMap((file) => hitsIn(git, commit, file));

/** Of those, what a commit brings that its parent has not in the same file: whose doing it is. */
export function brought(git: Git, commit: string): string[] {
  const what = (hit: string): string => hit.replace(/:\d+: /, ": ");
  return changed(git, `${commit}^`, commit).flatMap((file) => {
    const hits = hitsIn(git, commit, file);
    if (hits.length === 0 || !git.ok("cat-file", "-e", `${commit}^:${file}`)) return hits;
    const before = hitsIn(git, `${commit}^`, file).map(what);
    return hits.filter((hit) => !before.includes(what(hit)));
  });
}
