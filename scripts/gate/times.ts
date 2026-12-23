// How long a run of CI took, beside the last ones of its branch, and which job grew most: a gate that gets slower by a
// little with every landing is noticed by nobody until it has doubled. `bin/pr status` says it, and every run of CI in its
// summary. Usage, in GitHub Actions: bun scripts/gate/times.ts
import { appendFileSync } from "node:fs";

type Run = { id: number; head_branch: string; run_started_at: string };
type Job = { name: string; conclusion: string | null; started_at: string; completed_at: string | null };
export type Timed = { seconds: number; jobs: { name: string; seconds: number }[] };

const RUNS = 10;
/** A job that so many of them did not have is new, or packed anew, and has not grown. */
const KNOWN = 3;
/** They judge nothing, and end after the last leg. */
const OTHERS = ["check", "tidy"];

const since = (from: string, to: string): number => Math.round((Date.parse(to) - Date.parse(from)) / 1000);

/** From the start of the run to the end of its last leg. */
export function timed(run: Pick<Run, "run_started_at">, jobs: Job[]): Timed {
  const ran = jobs.filter((j) => !OTHERS.includes(j.name) && j.completed_at && j.conclusion !== "skipped" && j.conclusion !== "cancelled");
  return {
    seconds: Math.max(0, ...ran.map((j) => since(run.run_started_at, j.completed_at as string))),
    jobs: ran.map((j) => ({ name: j.name, seconds: since(j.started_at, j.completed_at as string) })),
  };
}

export function median(numbers: number[]): number {
  const sorted = numbers.toSorted((a, b) => a - b);
  const [low, high] = [sorted[(sorted.length - 1) >> 1] as number, sorted[sorted.length >> 1] as number];
  return Math.round((low + high) / 2);
}

export function compared(run: Timed, before: Timed[]): string {
  const took = `the last leg ended after ${run.seconds} s`;
  if (before.length === 0) return `${took}; no earlier run of this branch to compare with`;
  const usual = median(before.map((r) => r.seconds));
  const percent = Math.round((run.seconds / usual - 1) * 100);
  const [grown] = run.jobs
    .flatMap(({ name, seconds }) => {
      const was = before.flatMap((r) => r.jobs.filter((j) => j.name === name).map((j) => j.seconds));
      return was.length < KNOWN ? [] : [{ name, seconds, more: seconds - median(was) }];
    })
    .sort((a, b) => b.more - a.more);
  const most = grown && grown.more > 0 ? `; grew most: ${grown.name}, ${grown.seconds} s, ${grown.more} more than its median` : "";
  return `${took}, median of the last ${before.length}: ${usual} s (${percent < 0 ? "" : "+"}${percent} %)${most}`;
}

/** `ask` answers a path of GitHub's REST API, below the repository. */
export async function times(ask: (path: string) => Promise<unknown>, id: number | string): Promise<string> {
  const jobsOf = async (run: Run): Promise<Timed> => {
    const { jobs } = (await ask(`actions/runs/${run.id}/jobs?per_page=100`)) as { jobs: Job[] };
    return timed(run, jobs);
  };
  const run = (await ask(`actions/runs/${id}`)) as Run;
  const query = new URLSearchParams({ branch: run.head_branch, status: "success", per_page: String(RUNS + 1) });
  const { workflow_runs } = (await ask(`actions/workflows/ci.yml/runs?${query}`)) as { workflow_runs: Run[] };
  const before = workflow_runs.filter((r) => r.id < run.id).slice(0, RUNS);
  return compared(await jobsOf(run), await Promise.all(before.map(jobsOf)));
}

if (import.meta.main) {
  const {
    GITHUB_REPOSITORY: repo,
    GITHUB_TOKEN: token,
    GITHUB_API_URL: api,
    GITHUB_RUN_ID: id = "",
    GITHUB_STEP_SUMMARY: summary,
  } = process.env;
  const says = await times(async (path) => {
    const reply = await fetch(`${api}/repos/${repo}/${path}`, { headers: { authorization: `Bearer ${token}` } });
    if (!reply.ok) throw new Error(`GitHub answered ${reply.status} for ${path}`);
    return reply.json();
  }, id);
  console.log(`::notice title=how long this took::${says}`);
  if (summary) appendFileSync(summary, `${says}\n`);
}
