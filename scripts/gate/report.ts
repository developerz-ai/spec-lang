// What a run of CI did, for its summary: every job with its time and, where it is red, the command that repeats it here; the
// legs that were green already; how long it took beside the last runs. Usage, in GitHub Actions: bun scripts/gate/report.ts
import { appendFileSync } from "node:fs";
import { gateOf } from "./again.ts";
import { type Job, OTHERS, since, times } from "./times.ts";

const MARKS: Record<string, string> = { success: "✔", failure: "✗", timed_out: "✗ out of time", cancelled: "ended" };

/** Red first, then the longest first. `trusted`: the legs that did not run. */
export function report(jobs: Job[], trusted: string[]): string {
  const ran = jobs.filter((j) => !OTHERS.includes(j.name) && j.completed_at && j.conclusion !== "skipped");
  const seconds = (j: Job) => since(j.started_at, j.completed_at as string);
  const isRed = (j: Job) => Number(j.conclusion === "failure" || j.conclusion === "timed_out");
  const row = (j: Job): string => {
    const name = j.html_url ? `[${j.name}](${j.html_url})` : j.name;
    return `| ${MARKS[j.conclusion ?? ""] ?? j.conclusion} | ${name} | ${seconds(j)} | ${isRed(j) ? `\`${gateOf(j.name)}\`` : ""} |`;
  };
  const order = ran.toSorted((a, b) => isRed(b) - isRed(a) || seconds(b) - seconds(a));
  const table = ["| | Job | Seconds | Again, here |", "|---|---|---|---|", ...order.map(row)].join("\n");
  if (trusted.length === 0) return table;
  return `${table}\n\nGreen already for what they read, and not run: ${trusted.map((leg) => `\`${leg}\``).join(", ")}`;
}

if (import.meta.main) {
  const env = process.env;
  const ask = async (path: string): Promise<unknown> => {
    const reply = await fetch(`${env.GITHUB_API_URL}/repos/${env.GITHUB_REPOSITORY}/${path}`, {
      headers: { authorization: `Bearer ${env.GITHUB_TOKEN}` },
    });
    if (!reply.ok) throw new Error(`GitHub answered ${reply.status} for ${path}`);
    return reply.json();
  };
  const id = env.GITHUB_RUN_ID ?? "";
  const { jobs } = (await ask(`actions/runs/${id}/jobs?per_page=100`)) as { jobs: Job[] };
  const took = await times(ask, id);
  console.log(`::notice title=how long this took::${took}`);
  appendFileSync(env.GITHUB_STEP_SUMMARY ?? "/dev/stdout", `${report(jobs, (env.TRUSTED ?? "").split(" ").filter(Boolean))}\n\n${took}\n`);
}
