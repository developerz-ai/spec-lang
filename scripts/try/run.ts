// The gate on GitHub's machines, for work that has not landed. Usage: bin/try --help
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { parseArgs } from "node:util";
import { privateIn } from "../docs/private.ts";
import { gateOf } from "../gate/again.ts";
import { ROOT } from "../lib/files.ts";
import { jobLog, POLL_MS } from "../pr/gh.ts";
import { failure } from "../pr/state.ts";
import { readCopy } from "../queue/copy.ts";
import { home } from "../queue/home.ts";
import { cancel, dispatch, hasWaited, jobs, pullRef, pullWaitsElsewhere, type Run, runOf, runs, type Workflow } from "./github.ts";
import { inLine } from "./line.ts";

/**
 * GitHub runs 60 jobs of an organisation at once, for all its repositories. Tries together get this many, less what the other
 * runs of this one take, and none starts while a pull request waits.
 */
const MACHINES = 31;
/** A whole gate: the first jobs, and ten at once of each of its two kinds, which ci.yml sees to. */
const WHOLE = 22;
/** What a rehearsal of a release takes at once. */
const RELEASE = 9;
/** A leg is one job or a few, and the toolchain one before it; the judge has twelve, whatever languages are asked. */
const [A_LEG, JUDGE] = [3, 12];

/** How many machines a try of these legs takes at once, about. */
export function machinesFor(legs: string[]): number {
  if (legs.length === 0) return WHOLE;
  const isJudge = (leg: string) => /^corpus(-[a-z]+)?$/.test(leg);
  return Math.min(WHOLE, (legs.some(isJudge) ? JUDGE : 0) + legs.filter((leg) => !isJudge(leg)).length * A_LEG);
}

const HELP = `Usage: bin/try [leg|area]... [--name N] [--onto BRANCH] [--commit C] [--repo DIR]
       bin/try --release

Runs bin/check on GitHub for the files as they stand: the legs named, or every leg that is not green yet for what it
reads. The files are PUBLIC from then on: they are scanned for anything private or secret first, pushed as one commit to
the branch try/<name>, and the branch is deleted at the end. In a worktree of bin/take they are merged with what others have
landed first, and the name is the worktree's. A red job is shown at once, with the end of its log.
Tries share ${MACHINES} machines and stand in line for them, so name the legs you need: a whole gate takes ${WHOLE}. None starts while
jobs of a pull request wait for one. Where GitHub's limit of questions an hour is used up, it says so and waits for the
next hour's.

  --release      rehearses a release instead (.github/workflows/release.yml): built, packed and installed on every system,
                 and nothing published
  --name N       whose try it is; a new one of the same name ends the one before (default: the current branch)
  --onto BRANCH  a published branch the work stands on, whose green verdicts count (default: the current one, else main)
  --commit C     this commit instead of the files as they stand
  --repo DIR     the repository with the commit and the remote \`origin\` (default: this one)

Exit 0 when every leg is green, 1 when one is red, 2 on usage.`;

/** So long a job may wait for a machine before machines count as short. */
const PATIENCE_MS = 30_000;
const TAIL = 30;

class UsageError extends Error {}

class Git {
  constructor(private readonly dir: string) {}
  private spawn(args: string[], index?: string) {
    return Bun.spawnSync(["git", ...args], { cwd: this.dir, env: index ? { ...process.env, GIT_INDEX_FILE: index } : process.env });
  }
  ok(...args: string[]): boolean {
    return this.spawn(args).exitCode === 0;
  }
  bytes(args: string[], index?: string): Buffer {
    const r = this.spawn(args, index);
    if (r.exitCode !== 0) throw new Error(`git ${args[0]}: ${r.stderr.toString().trim()}`);
    return r.stdout;
  }
  run(...args: string[]): string {
    return this.bytes(args).toString().trim();
  }

  /** The files as they stand, without what is ignored, as a tree; the index stays as it is. */
  standing(): string {
    const dir = mkdtempSync(join(tmpdir(), "try-"));
    try {
      const index = join(dir, "index");
      this.bytes(["read-tree", "HEAD"], index);
      this.bytes(["add", "-A", ":/"], index);
      return this.bytes(["write-tree"], index).toString().trim();
    } finally {
      rmSync(dir, { recursive: true });
    }
  }
}

/** The only place that names a branch to push to or to delete: nothing outside try/ can come out of it. */
export function tryRef(name: string): string {
  if (!/^[A-Za-z0-9][\w.-]*$/.test(name) || name.includes("..") || /\.(lock)?$/.test(name))
    throw new Error(`--name ${name}: letters, digits, \`-\`, \`_\` and \`.\``);
  return `refs/heads/try/${name}`;
}

/** What the published commit does not have yet, scanned; a line for each place that must not be published. */
function scan(git: Git, published: string, commit: string): string[] {
  const files = git.bytes(["diff", "--name-only", "-z", "--no-renames", "--diff-filter=d", published, commit]).toString();
  return files
    .split("\0")
    .filter(Boolean)
    .flatMap((file) => privateIn(file, git.bytes(["cat-file", "blob", `${commit}:${file}`])));
}

/** Why no try that takes so many machines may start now, nothing when one may. */
async function why(own: string, machines: number): Promise<string | undefined> {
  const tries: string[] = [];
  let taken = 0;
  for (const r of (await runs()).filter((r) => !r.done && r.branch !== own)) {
    const all = await jobs(r.id);
    const open = all.filter((j) => j.status !== "completed");
    // The first job says which others there are.
    taken += all.some((j) => j.name === "scope" && j.status === "completed") ? open.length : WHOLE;
    if (r.branch.startsWith("try/")) tries.push(r.branch);
    else if (open.some((j) => hasWaited(j, PATIENCE_MS))) return `jobs of ${r.branch} wait for a machine`;
  }
  if (tries.length > 0 && taken + machines > MACHINES) return `${tries.join(", ")} ${tries.length > 1 ? "have" : "has"} the machines`;
  return (await pullWaitsElsewhere(PATIENCE_MS)) ? "a pull request of another repository waits for a machine" : undefined;
}

/** Ends when a try that takes so many machines may start. Only the first of the line asks. */
async function turn(own: string, machines: number): Promise<void> {
  for (let told = ""; ; await Bun.sleep(POLL_MS)) {
    const reason = await why(own, machines);
    if (!reason) return;
    if (reason !== told) console.log(`waiting: ${reason}`);
    told = reason;
  }
}

async function found(workflow: Workflow, sha: string): Promise<Run> {
  for (let left = 15; left > 0; left--, await Bun.sleep(POLL_MS / 5)) {
    const run = (await runs(workflow)).find((r) => r.sha === sha);
    if (run) return run;
  }
  throw new Error("GitHub started no run within 90 seconds");
}

/** Shows each red job as it ends; the run at its end. */
async function watch(run: Run, isGate: boolean): Promise<number> {
  const seen = new Set<number>();
  for (;;) {
    const all = await jobs(run.id);
    const now = all.some((j) => j.status !== "completed") ? undefined : await runOf(run.id);
    for (const job of all.filter((j) => j.status === "completed" && !seen.has(j.id))) {
      seen.add(job.id);
      // The last job only reports the others.
      if (["success", "skipped", "cancelled"].includes(job.conclusion ?? "") || job.name === "check") continue;
      console.log(`✗ ${job.name}   ${isGate ? `here: ${gateOf(job.name)}   ` : ""}${job.url}`);
      for (const line of failure(await jobLog(job.id, POLL_MS / 5)).slice(-TAIL)) console.log(`  ${line}`);
    }
    if (now?.done) {
      const red = all.filter((j) => j.conclusion === "failure" || j.conclusion === "timed_out").map((j) => j.name);
      if (now.conclusion === "success") console.log(`✔ green: ${all.length} jobs   ${run.url}`);
      else console.log(`${now.conclusion}: ${red.filter((n) => n !== "check").join(", ")}   ${run.url}`);
      return now.conclusion === "success" ? 0 : 1;
    }
    await Bun.sleep(POLL_MS);
  }
}

async function main(): Promise<number> {
  const { values, positionals: legs } = parseArgs({
    allowPositionals: true,
    options: {
      help: { type: "boolean", short: "h" },
      release: { type: "boolean" },
      name: { type: "string" },
      onto: { type: "string" },
      commit: { type: "string" },
      repo: { type: "string" },
    },
  });
  if (values.help) {
    console.log(HELP);
    return 0;
  }
  if (values.release && legs.length > 0) throw new UsageError("--release takes no legs: a release has none");
  let { repo, name, commit } = values;
  if (repo === undefined && readCopy(ROOT) !== undefined) {
    const { queue, folder, copy = "" } = home(ROOT);
    const { commit: merged, conflicts } = queue.merged(copy, ROOT);
    if (conflicts.length > 0) {
      console.error(`these files conflict with what landed since; bin/take marks the places:\n  ${conflicts.join("\n  ")}`);
      return 1;
    }
    [repo, name, commit] = [folder, name ?? copy, merged];
  }
  const git = new Git(repo ?? ROOT);
  // As it is written and as git rewrites it: gh runs in this folder, which may be no checkout of that repository.
  const urls = [git.run("config", "remote.origin.url"), git.run("remote", "get-url", "origin")];
  const [github] = urls.flatMap((url) => /github\.com[:/](.+?)(?:\.git)?$/.exec(url)?.[1] ?? []);
  if (github) process.env.GH_REPO = github;

  const current = git.run("branch", "--show-current");
  const ref = tryRef(name ?? current.replaceAll("/", "-"));
  const branch = ref.replace("refs/heads/", "");
  const publishedAt = (name: string) => (name ? git.run("ls-remote", "origin", `refs/heads/${name}`).split("\t")[0] : undefined);
  const onto = values.onto ?? (publishedAt(current) ? current : "main");
  const published = publishedAt(onto);
  if (!published) throw new Error(`origin has no branch ${onto}`);
  if (!git.ok("cat-file", "-e", `${published}^{commit}`)) git.run("fetch", "--quiet", "--no-write-fetch-head", "origin", published);

  // One commit on what is published already: no commit of this machine is published with it.
  const tree = commit ? git.run("rev-parse", `${commit}^{tree}`) : git.standing();
  const sha = git.run("commit-tree", tree, "-p", published, "-m", `${branch}: not landed, deleted when its run ends`);
  const hits = scan(git, published, sha);
  if (hits.length > 0) {
    console.error(`nothing was pushed, this must not be published:\n  ${hits.join("\n  ")}`);
    return 1;
  }

  let run: Run | undefined;
  let pushed = false;
  const end = () => {
    // Only what this call has pushed: a newer try of the name may have taken the branch.
    if (pushed && !git.ok("push", "--quiet", `--force-with-lease=${ref}:${sha}`, "origin", `:${ref}`))
      console.log(`${branch} is another try's now`);
    pushed = false;
  };
  for (const signal of ["SIGINT", "SIGTERM"] as const)
    process.on(signal, () => {
      try {
        if (run) cancel(run.id);
      } catch (e) {
        console.error(`the run goes on, ${run?.url}: ${(e as Error).message}`);
      }
      end();
      process.exit(130);
    });

  try {
    const line = await inLine(join(git.run("rev-parse", "--path-format=absolute", "--git-common-dir"), "try.lock"), (before) =>
      console.log(`in line, ${before} before this one`),
    );
    try {
      await turn(branch, values.release ? RELEASE : machinesFor(legs));
      git.run("push", "--quiet", "--force", "origin", `${sha}:${ref}`);
      pushed = true;
      const workflow = values.release ? "release.yml" : "ci.yml";
      await dispatch(workflow, branch, values.release ? {} : { scratch: "false", legs: legs.join(" "), verdicts: await pullRef(onto) });
      run = await found(workflow, sha);
    } finally {
      line();
    }
    console.log(`${branch} runs: ${run.url}`);
    return await watch(run, !values.release);
  } finally {
    end();
  }
}

if (import.meta.main) {
  try {
    process.exit(await main());
  } catch (e) {
    const error = e as Error & { code?: string };
    console.error(`bin/try: ${error.message}`);
    process.exit(error instanceof UsageError || error.code?.startsWith("ERR_PARSE_ARGS") ? 2 : 1);
  }
}
