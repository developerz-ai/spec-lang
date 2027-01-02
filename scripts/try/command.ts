// `bin/try --run`: one command on a machine of GitHub, for what no leg asks. The job `run` of ci.yml carries it out.
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { privateIn } from "../docs/private.ts";
import { ask, jobLog, POLL_MS } from "../pr/gh.ts";
import { failure } from "../pr/state.ts";
import { type Job, jobs, type Run, runOf } from "./github.ts";

/** What each system is called there. */
export const SYSTEMS = { linux: "ubuntu-24.04", macos: "macos-15", windows: "windows-2025" };
export type Command = { run: string; on: keyof typeof SYSTEMS; minutes: number; keep: string[] };

/** What a dispatch of ci.yml is told. */
export const inputs = ({ run, on, minutes, keep }: Command): Record<string, string> => ({
  scratch: "false",
  run,
  on: SYSTEMS[on],
  minutes: String(minutes),
  keep: keep.join("\n"),
});

/** The places of a command that must not be published: it stands in the log for everybody to read. */
export const hits = ({ run, keep }: Command): string[] => privateIn("command.sh", new TextEncoder().encode([run, ...keep].join("\n")));

/** The job when it is over; nothing when the run has ended without one. */
async function over(run: Run): Promise<Job | undefined> {
  for (;;) {
    const its = async () => (await jobs(run.id)).find((j) => j.name === "run");
    const job = await its();
    if (job?.status === "completed") return job;
    // Of a run that is over they are all there: the job may have come and ended between the two questions.
    if (job === undefined && (await runOf(run.id)).done) return await its();
    await Bun.sleep(POLL_MS);
  }
}

/** Lays a folder there in place of what there was, which stays until the new one is there whole. */
export function replace(from: string, to: string): void {
  mkdirSync(dirname(to), { recursive: true });
  const beside = mkdtempSync(`${to}.`);
  try {
    cpSync(from, join(beside, "new"), { recursive: true });
    if (existsSync(to)) renameSync(to, join(beside, "old"));
    renameSync(join(beside, "new"), to);
  } finally {
    rmSync(beside, { recursive: true, force: true });
  }
}

/** Shows what the command said, lays what was to be kept into `to`, and gives the command's exit code. */
export async function result(run: Run, { minutes }: Command, to: string): Promise<number> {
  const job = await over(run);
  if (job === undefined) {
    console.error(`bin/try: the run has ended before it came to the command: ${run.url}`);
    return 1;
  }
  const dir = mkdtempSync(join(tmpdir(), "try-run-"));
  try {
    try {
      await ask("run", "download", String(run.id), "--name", "run", "--dir", dir);
    } catch {
      // It never came to the command.
      for (const line of failure(await jobLog(job.id, POLL_MS / 5))) console.log(line);
      console.error(`bin/try: the machine was not ready for the command, which has not run: ${job.url}`);
      return 1;
    }
    process.stdout.write(readFileSync(join(dir, "output")));
    if (existsSync(join(dir, "kept"))) {
      replace(join(dir, "kept"), to);
      console.error(`kept in ${to}`);
    }
    if (existsSync(join(dir, "code"))) {
      const code = Number(readFileSync(join(dir, "code"), "utf8"));
      if (code !== 0 || job.conclusion === "success") return code;
      console.error(`bin/try: the command ended well, and what it was to leave did not come whole: ${job.url}`);
      return 1;
    }
    console.error(`bin/try: ended after ${minutes} minutes; --minutes N gives it more`);
    return 124;
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}
