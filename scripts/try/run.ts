// The gate on GitHub's machines, for work that has not landed. Usage: bin/try --help

import { join } from "node:path";
import { parseArgs } from "node:util";
import { gateOf } from "../gate/again.ts";
import { ROOT } from "../lib/files.ts";
import { jobLog, POLL_MS } from "../pr/gh.ts";
import { failure } from "../pr/state.ts";
import { readCopy } from "../queue/copy.ts";
import { home } from "../queue/home.ts";
import { type Command, inputs, hits as privateInCommand, result, SYSTEMS } from "./command.ts";
import { Git, scan, tryRef } from "./git.ts";
import { cancel, dispatch, found, jobs, pullRef, type Run, runOf } from "./github.ts";
import { shared } from "./hear.ts";
import { inLine } from "./line.ts";
import { status } from "./status.ts";
import { MACHINES, machinesFor, RELEASE, turn, WHOLE } from "./turn.ts";

const HELP = `Usage: bin/try [leg|area]... [--name N] [--onto BRANCH] [--commit C] [--repo DIR]
       bin/try --release
       bin/try --status
       bin/try --run <command> [--on linux|macos|windows] [--minutes N] [--keep PATH]...

Runs bin/check on GitHub for the files as they stand: the legs named, or every leg that is not green yet for what it
reads. The files are PUBLIC from then on: they are scanned for anything private or secret first, pushed as one commit to
the branch try/<name>, and the branch is deleted at the end; where a try was ended by force, the next one does it a day later.
In a worktree of bin/take they are merged with what others have landed first, and the name is the worktree's. A red job is
shown at once, with the end of its log.
Tries share ${MACHINES} machines and stand in line for them, so name the legs you need: a whole gate takes ${WHOLE}. For a quarter of
an hour each it gives way to landings and to pull requests that wait for one, also those of other repositories; then it
stands in GitHub's line with them. Where GitHub's limit of questions an hour is used up, it says so and waits for the next
hour's.

  --release      rehearses a release instead (.github/workflows/release.yml): built, packed and installed on every system,
                 and nothing published
  --status       what runs there now and how far it is, who stands in line here, and how the last ones ended
  --run COMMAND  runs this in bash on one machine there, on the files as they stand, and nothing of the gate: Rust, nextest,
                 Bun, Ruby, uv and clang-format are there, and but for Windows $SPEC_LANG is the toolchain of these files.
                 What it says is printed here at its end, and its exit code is this one's; 124 when it took too long.
                 The command and what it says are PUBLIC as the files are
  --on SYSTEM    where: linux (default), macos or windows
  --minutes N    how long it may take, 150 at most (default 30)
  --keep PATH    a file or a folder that it leaves, brought back into tmp/kept/<name>/
  --name N       whose try it is; a new one of the same name ends the one before (default: the current branch)
  --onto BRANCH  a published branch the work stands on, whose green verdicts count (default: the current one, else main)
  --commit C     this commit as it is instead of the files as they stand: nothing is merged with it
  --repo DIR     the repository with the commit and the remote \`origin\` (default: this one)

Exit 0 when every leg is green, 1 when one is red, 2 on usage.`;

const TAIL = 30;

class UsageError extends Error {}

/** The job of ci.yml ends after half an hour more. */
const MOST = 150;

/** What `--run` and the options beside it say. */
function asCommand({
  run,
  on = "linux",
  minutes = "30",
  keep = [],
}: {
  run?: string;
  on?: string;
  minutes?: string;
  keep?: string[];
}): Command | undefined {
  if (run === undefined) return undefined;
  if (!Object.hasOwn(SYSTEMS, on)) throw new UsageError(`--on ${on}: one of ${Object.keys(SYSTEMS).join(", ")}`);
  if (!/^\d+$/.test(minutes) || +minutes < 1 || +minutes > MOST) throw new UsageError(`--minutes ${minutes}: 1 to ${MOST}`);
  if (run.trim() === "") throw new UsageError("--run: which command?");
  return { run, on: on as Command["on"], minutes: Number(minutes), keep };
}

/** The commit that is asked for, alone; it says so where the files of the folder are others. */
function named(git: Git, name: string): string {
  const commit = git.run("rev-parse", "--verify", `${name}^{commit}`);
  if (git.run("rev-parse", "--is-inside-work-tree") === "true" && git.standing() !== git.run("rev-parse", `${commit}^{tree}`))
    console.log(`only ${commit.slice(0, 9)} is tried: the files here differ from it, and stay here`);
  return commit;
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
      const of = (...ends: string[]) => all.filter((j) => j.name !== "check" && ends.includes(j.conclusion ?? "")).map((j) => j.name);
      // GitHub calls a job cancelled that ran out of its time. It has said nothing, and is no less red for that.
      const ended = of("cancelled").map((name) => `${name} (ended before it had an answer)`);
      if (now.conclusion === "success") console.log(`✔ green: ${all.length} jobs   ${run.url}`);
      else console.log(`${now.conclusion}: ${[...of("failure", "timed_out"), ...ended].join(", ")}   ${run.url}`);
      return now.conclusion === "success" ? 0 : 1;
    }
    await Bun.sleep(POLL_MS);
  }
}

/** What is asked from now on is about this repository. */
function asking(git: Git): Git {
  const github = git.github();
  if (github) process.env.GH_REPO = github;
  shared.dir = git.common("github");
  return git;
}

async function main(): Promise<number> {
  const { values, positionals: legs } = parseArgs({
    allowPositionals: true,
    options: {
      help: { type: "boolean", short: "h" },
      release: { type: "boolean" },
      status: { type: "boolean" },
      run: { type: "string" },
      on: { type: "string" },
      minutes: { type: "string" },
      keep: { type: "string", multiple: true },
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
  const command = asCommand(values);
  if (command && legs.length > 0) throw new UsageError("--run takes one command, as one argument");
  if (command && values.release) throw new UsageError("--release rehearses a release, --run runs a command: one of them");
  let { repo, name } = values;
  if (values.status) {
    const here = asking(new Git(repo ?? ROOT));
    for (const line of await status(here.common("try.lock"))) console.log(line);
    return 0;
  }
  // Said of the folder this is about, before it is looked for in the repository: HEAD is another commit there.
  let commit = values.commit === undefined ? undefined : named(new Git(repo ?? ROOT), values.commit);
  if (repo === undefined && readCopy(ROOT) !== undefined) {
    const { queue, folder, copy = "" } = home(ROOT);
    [repo, name] = [folder, name ?? copy];
    if (commit === undefined) {
      const { commit: merged, conflicts } = queue.merged(copy, ROOT);
      if (conflicts.length > 0) {
        console.error(`these files conflict with what landed since; bin/take marks the places:\n  ${conflicts.join("\n  ")}`);
        return 1;
      }
      commit = merged;
    }
  }
  const git = asking(new Git(repo ?? ROOT));

  const current = git.run("branch", "--show-current");
  const ref = tryRef(name ?? current.replaceAll("/", "-"));
  const branch = ref.replace("refs/heads/", "");
  const publishedAt = (name: string) => (name ? git.run("ls-remote", "origin", `refs/heads/${name}`).split("\t")[0] : undefined);
  const onto = values.onto ?? (publishedAt(current) ? current : "main");
  const published = publishedAt(onto);
  if (!published) throw new Error(`origin has no branch ${onto}`);
  if (!git.ok("cat-file", "-e", `${published}^{commit}`)) git.run("fetch", "--quiet", "--no-write-fetch-head", "origin", published);

  const tree = commit ? git.run("rev-parse", `${commit}^{tree}`) : git.standing();
  const sha = git.onto(published, tree, ref);
  const hits = [...scan(git, published, sha), ...(command ? privateInCommand(command) : [])];
  if (hits.length > 0) {
    console.error(`nothing was pushed, this must not be published:\n  ${hits.join("\n  ")}`);
    return 1;
  }

  let run: Run | undefined;
  let pushed = false;
  const end = () => {
    // Only what this call has pushed: a newer try of the name may have taken the branch.
    if (pushed && !git.away(ref, sha)) console.log(`${branch} is another try's now`);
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
    const line = await inLine(git.common("try.lock"), (before) => console.log(`in line, ${before} before this one`));
    try {
      await turn(branch, command ? 1 : values.release ? RELEASE : machinesFor(legs));
      git.run("push", "--quiet", "--force", "origin", `${sha}:${ref}`);
      pushed = true;
      const workflow = values.release ? "release.yml" : "ci.yml";
      const gate = async () => ({ scratch: "false", legs: legs.join(" "), verdicts: await pullRef(onto) });
      await dispatch(workflow, branch, command ? inputs(command) : values.release ? {} : await gate());
      run = await found(workflow, sha);
    } finally {
      line();
    }
    console.log(`${branch} runs: ${run.url}`);
    try {
      for (const left of git.leftBehind()) console.log(`${left} was left behind more than a day ago, and is deleted now`);
    } catch (e) {
      // Of this run it says nothing, and the next try looks again.
      console.log(`what earlier ones have left behind stays for now: ${(e as Error).message}`);
    }
    return command ? await result(run, command, join(ROOT, "tmp/kept", branch.replace("try/", ""))) : await watch(run, !values.release);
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
