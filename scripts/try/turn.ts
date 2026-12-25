// When a try may start: GitHub's machines are shared, with others of the organisation too.
import { POLL_MS } from "../pr/gh.ts";
import { hasWaited, jobs, pullWaitsElsewhere, runs } from "./github.ts";

/**
 * GitHub runs 60 jobs of an organisation at once, for all its repositories. Tries together get this many, less what the other
 * runs of this one take, and none starts while a pull request waits. The queue's runs, which every agent waits for, go by
 * the pull requests alone.
 */
export const MACHINES = 31;
/** A whole gate: the first jobs, and ten at once of each of its two kinds, which ci.yml sees to. */
export const WHOLE = 22;
/** What a rehearsal of a release takes at once. */
export const RELEASE = 9;
/** A leg is one job or a few, and the toolchain one before it; the judge has twelve, whatever languages are asked. */
const [A_LEG, JUDGE] = [3, 12];

/** How many machines a try of these legs takes at once, about. */
export function machinesFor(legs: string[]): number {
  if (legs.length === 0) return WHOLE;
  const isJudge = (leg: string) => /^corpus(-[a-z]+)?$/.test(leg);
  return Math.min(WHOLE, (legs.some(isJudge) ? JUDGE : 0) + legs.filter((leg) => !isJudge(leg)).length * A_LEG);
}

/** So long a job may wait for a machine before machines count as short. */
const PATIENCE_MS = 30_000;

/** Why no try that takes so many machines may start now, nothing when one may; of a run of the queue nobody asks how many. */
async function why(own: string, machines?: number): Promise<string | undefined> {
  const tries: string[] = [];
  let taken = 0;
  for (const r of (await runs()).filter((r) => !r.done && r.branch !== own)) {
    const isTry = r.branch.startsWith("try/");
    if (isTry && machines === undefined) continue;
    const all = await jobs(r.id);
    const open = all.filter((j) => j.status !== "completed");
    // The first job says which others there are.
    taken += all.some((j) => j.name === "scope" && j.status === "completed") ? open.length : WHOLE;
    if (isTry) tries.push(r.branch);
    else if (open.some((j) => hasWaited(j, PATIENCE_MS))) return `jobs of ${r.branch} wait for a machine`;
  }
  if (tries.length > 0 && taken + (machines ?? 0) > MACHINES)
    return `${tries.join(", ")} ${tries.length > 1 ? "have" : "has"} the machines`;
  return (await pullWaitsElsewhere(PATIENCE_MS)) ? "a pull request of another repository waits for a machine" : undefined;
}

/** Ends when one that takes so many machines may start. Of the tries only the first of the line asks. */
export async function turn(own: string, machines?: number, say = console.log, wait = () => Bun.sleep(POLL_MS)): Promise<void> {
  for (let told = ""; ; await wait()) {
    const reason = await why(own, machines);
    if (!reason) return;
    if (reason !== told) say(`waiting: ${reason}`);
    told = reason;
  }
}
