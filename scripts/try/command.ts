// `bin/try --run`: one command on a machine of GitHub, for what no leg asks. The job `run` of ci.yml carries it out.
import { cpSync, existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { privateIn } from "../docs/private.ts";
import { ask, jobLog, POLL_MS } from "../pr/gh.ts";
import { failure } from "../pr/state.ts";
import { type Job, jobs, type Run } from "./github.ts";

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

async function over(run: Run): Promise<Job> {
  for (;;) {
    const job = (await jobs(run.id)).find((j) => j.name === "run");
    if (job?.status === "completed") return job;
    await Bun.sleep(POLL_MS);
  }
}

/** Shows what the command said, lays what was to be kept into `to`, and gives the command's exit code. */
export async function result(run: Run, { minutes }: Command, to: string): Promise<number> {
  const job = await over(run);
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
      rmSync(to, { recursive: true, force: true });
      cpSync(join(dir, "kept"), to, { recursive: true });
      console.error(`kept in ${to}`);
    }
    if (existsSync(join(dir, "code"))) return Number(readFileSync(join(dir, "code"), "utf8"));
    console.error(`bin/try: ended after ${minutes} minutes; --minutes N gives it more`);
    return 124;
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}
