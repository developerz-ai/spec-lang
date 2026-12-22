// The GitHub side of bin/try: the runs of ci.yml, their jobs, and starting one.
import { gh } from "../pr/gh.ts";

export type Run = { id: number; branch: string; sha: string; done: boolean; conclusion: string; url: string };
export type Job = { id: number; name: string; status: string; conclusion: string | null; since: number; url: string };

/** How often GitHub is asked; the tests have no time to lose. */
export const POLL_MS = Number(process.env.TRY_POLL_MS ?? 10_000);

const WORKFLOW = "repos/{owner}/{repo}/actions/workflows/ci.yml";

type Answer = { id: number; head_branch: string; head_sha: string; status: string; conclusion: string | null; html_url: string };

/** What another try may mend: GitHub or the way to it, not the question. */
const PASSING = /HTTP (5\d\d|429)|time(d )?out|connect|reset|EOF|TLS/i;

/** Reads an answer; a try lasts minutes and asks often, so one request that gets lost does not end it. */
async function read<T>(path: string): Promise<T> {
  for (let left = 3; ; left--) {
    try {
      return JSON.parse(gh("api", path)) as T;
    } catch (e) {
      if (left === 0 || !PASSING.test((e as Error).message)) throw e;
      await Bun.sleep(POLL_MS);
    }
  }
}

/** The newest runs of the workflow, of every branch. */
export async function runs(): Promise<Run[]> {
  const { workflow_runs } = await read<{ workflow_runs: Answer[] }>(`${WORKFLOW}/runs?per_page=50`);
  return workflow_runs.map((r) => ({
    id: r.id,
    branch: r.head_branch,
    sha: r.head_sha,
    done: r.status === "completed",
    conclusion: r.conclusion ?? "",
    url: r.html_url,
  }));
}

export async function jobs(run: number): Promise<Job[]> {
  type Raw = { id: number; name: string; status: string; conclusion: string | null; created_at: string; html_url: string };
  const answer = await read<{ jobs: Raw[] }>(`repos/{owner}/{repo}/actions/runs/${run}/jobs?per_page=100`);
  return answer.jobs.map((j) => ({ ...j, since: Date.parse(j.created_at), url: j.html_url }));
}

/** GitHub may not know a branch yet that was pushed a moment ago. */
export async function dispatch(ref: string, inputs: Record<string, string>): Promise<void> {
  const fields = Object.entries(inputs).flatMap(([name, value]) => ["-f", `inputs[${name}]=${value}`]);
  for (let left = 5; ; left--) {
    try {
      gh("api", "--method", "POST", `${WORKFLOW}/dispatches`, "-f", `ref=${ref}`, ...fields);
      return;
    } catch (e) {
      if (left === 0 || !/no ref found/i.test((e as Error).message)) throw e;
      await Bun.sleep(POLL_MS / 5);
    }
  }
}

export const cancel = (run: number): string => gh("api", "--method", "POST", `repos/{owner}/{repo}/actions/runs/${run}/cancel`);

/** The ref that the runs of a branch's pull request keep their caches under; none when it has no pull request. */
export function pullRef(branch: string): string {
  const number = gh("pr", "list", "--head", branch, "--json", "number", "--jq", ".[0].number // empty").trim();
  return number ? `refs/pull/${number}/merge` : "";
}

export const logOf = (job: number): string => gh("api", "--allow-escape-sequences", `repos/{owner}/{repo}/actions/jobs/${job}/logs`);
