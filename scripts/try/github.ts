// The GitHub side of bin/try: the runs of a workflow, their jobs, and starting one.
import { ask, gh, POLL_MS } from "../pr/gh.ts";

export type Run = { id: number; branch: string; sha: string; done: boolean; conclusion: string; url: string };
export type Job = { id: number; name: string; status: string; conclusion: string | null; since: number; url: string };

export type Workflow = "ci.yml" | "release.yml";
const at = (workflow: Workflow): string => `repos/{owner}/{repo}/actions/workflows/${workflow}`;

type Answer = { id: number; head_branch: string; head_sha: string; status: string; conclusion: string | null; html_url: string };

/** What another try may mend: GitHub or the way to it, not the question. */
const PASSING = /HTTP (5\d\d|429)|time(d )?out|connect|reset|EOF|TLS/i;
/** And of a run whose number GitHub has given itself: it may not find one that began a moment ago. */
const PASSING_OF_RUN = new RegExp(`HTTP 404|${PASSING.source}`, "i");

/** Reads an answer; a try lasts minutes and asks often, so one request that gets lost does not end it. */
async function read<T>(path: string, passing = PASSING): Promise<T> {
  for (let left = 3; ; left--) {
    try {
      return JSON.parse(await ask("api", path)) as T;
    } catch (e) {
      if (left === 0 || !passing.test((e as Error).message)) throw e;
      await Bun.sleep(POLL_MS);
    }
  }
}

const asRun = (r: Answer): Run => ({
  id: r.id,
  branch: r.head_branch,
  sha: r.head_sha,
  done: r.status === "completed",
  conclusion: r.conclusion ?? "",
  url: r.html_url,
});

/** The newest runs of the workflow, of every branch. */
export async function runs(workflow: Workflow = "ci.yml"): Promise<Run[]> {
  return (await read<{ workflow_runs: Answer[] }>(`${at(workflow)}/runs?per_page=50`)).workflow_runs.map(asRun);
}

export const runOf = async (id: number): Promise<Run> =>
  asRun(await read<Answer>(`repos/{owner}/{repo}/actions/runs/${id}`, PASSING_OF_RUN));

export async function jobs(run: number, repo = "{owner}/{repo}"): Promise<Job[]> {
  type Raw = { id: number; name: string; status: string; conclusion: string | null; created_at: string; html_url: string };
  const answer = await read<{ jobs: Raw[] }>(`repos/${repo}/actions/runs/${run}/jobs?per_page=100`, PASSING_OF_RUN);
  // GitHub has been seen to call a job `in_progress` for good that had ended with a conclusion, in a run that was over.
  const status = (j: Raw): string => (j.conclusion === null ? j.status : "completed");
  return answer.jobs.map((j) => ({ ...j, status: status(j), since: Date.parse(j.created_at), url: j.html_url }));
}

/** Whether a job has waited so long for a machine. */
export const hasWaited = (job: Job, patience: number): boolean => job.status === "queued" && Date.now() - job.since > patience;

/** What `path` answers; undefined when this login may not see it, or it is not there. */
async function visible<T>(path: string): Promise<T | undefined> {
  try {
    return await read<T>(path);
  } catch (e) {
    if (/HTTP 40[34]/.test((e as Error).message)) return undefined;
    throw e;
  }
}

const HOUR_MS = 60 * 60 * 1000;
const isYounger = (at: string, than: number): boolean => Date.now() - Date.parse(at) < than;

/**
 * Whether a pull request of another repository has waited so long for a machine: those of an organisation share them. It sees what
 * this login may. Of a day only: GitHub calls runs queued that nothing has come of for months. And only where somebody has pushed
 * within two hours: it is a question for each of twenty repositories, 27 s together, each time anybody who waits asks again.
 */
export async function pullWaitsElsewhere(patience: number): Promise<boolean> {
  type Repo = { full_name: string; pushed_at: string };
  const all = (await visible<Repo[]>("orgs/{owner}/repos?sort=pushed&per_page=20")) ?? [];
  for (const { full_name: repo } of all.filter((r) => r.full_name !== process.env.GH_REPO && isYounger(r.pushed_at, 2 * HOUR_MS))) {
    type Waiting = { workflow_runs: { id: number; created_at: string }[] };
    const waiting = await visible<Waiting>(`repos/${repo}/actions/runs?status=queued&event=pull_request&per_page=20`);
    for (const run of waiting?.workflow_runs.filter((r) => isYounger(r.created_at, 24 * HOUR_MS)) ?? [])
      if ((await jobs(run.id, repo)).some((job) => hasWaited(job, patience))) return true;
  }
  return false;
}

/** GitHub may not know a branch yet that was pushed a moment ago. */
export async function dispatch(workflow: Workflow, ref: string, inputs: Record<string, string>): Promise<void> {
  const fields = Object.entries(inputs).flatMap(([name, value]) => ["-f", `inputs[${name}]=${value}`]);
  for (let left = 5; ; left--) {
    try {
      await ask("api", "--method", "POST", `${at(workflow)}/dispatches`, "-f", `ref=${ref}`, ...fields);
      return;
    } catch (e) {
      if (left === 0 || !/no ref found/i.test((e as Error).message)) throw e;
      await Bun.sleep(POLL_MS / 5);
    }
  }
}

/** The run that a dispatch has started on this commit. */
export async function found(workflow: Workflow, sha: string): Promise<Run> {
  for (let left = 15; left > 0; left--, await Bun.sleep(POLL_MS / 5)) {
    const run = (await runs(workflow)).find((r) => r.sha === sha);
    if (run) return run;
  }
  throw new Error("GitHub started no run within 90 seconds");
}

/** How many files the jobs of a run have uploaded. */
export async function artifacts(run: number): Promise<number> {
  return (await read<{ total_count: number }>(`repos/{owner}/{repo}/actions/runs/${run}/artifacts?per_page=1`, PASSING_OF_RUN)).total_count;
}

export const cancel = (run: number): string => gh("api", "--method", "POST", `repos/{owner}/{repo}/actions/runs/${run}/cancel`);

/** The ref that the runs of a branch's pull request keep their caches under; none when it has no pull request. */
export async function pullRef(branch: string): Promise<string> {
  const number = (await ask("pr", "list", "--head", branch, "--json", "number", "--jq", ".[0].number // empty")).trim();
  return number ? `refs/pull/${number}/merge` : "";
}
