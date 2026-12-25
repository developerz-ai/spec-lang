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

/** The runs of the queue, for which every agent waits: scripts/queue/remote.ts. */
const isQueue = (branch: string): boolean => /^try\/queue(-|$)/.test(branch);

/** So long, 15 minutes, a try gives way to landings: a run of the queue takes less, but one comes after the other. */
const GIVES_WAY_MS = 30 * POLL_MS;

type Reason = { says: string; isQueue?: true };

/** Why no try that takes so many machines may start now, nothing when one may; of a run of the queue nobody asks how many. */
async function why(own: string, machines?: number): Promise<Reason[]> {
  const [tries, landings]: [string[], string[]] = [[], []];
  const reasons: Reason[] = [];
  let [taken, byLandings] = [0, 0];
  for (const r of (await runs()).filter((r) => !r.done && r.branch !== own)) {
    const isTry = r.branch.startsWith("try/");
    if (isTry && machines === undefined) continue;
    const all = await jobs(r.id);
    const open = all.filter((j) => j.status !== "completed");
    // Of another try that says nothing: ci.yml holds its jobs back, and GitHub calls those queued too.
    const waits = (!isTry || isQueue(r.branch)) && open.some((j) => hasWaited(j, PATIENCE_MS));
    if (!isTry && waits) return [{ says: `jobs of ${r.branch} wait for a machine` }];
    // The first job says which others there are.
    const takes = all.some((j) => j.name === "scope" && j.status === "completed") ? open.length : WHOLE;
    if (isQueue(r.branch)) {
      landings.push(r.branch);
      byLandings += takes;
      if (waits) reasons.push({ says: `a landing goes first, and jobs of ${r.branch} wait for a machine`, isQueue: true });
    } else {
      taken += takes;
      if (isTry) tries.push(r.branch);
    }
  }
  if (machines !== undefined) {
    const have = (branches: string[]): string => `${branches.join(", ")} ${branches.length > 1 ? "have" : "has"} the machines`;
    if (tries.length > 0 && taken + machines > MACHINES) reasons.push({ says: have(tries) });
    else if (landings.length > 0 && taken + byLandings + machines > MACHINES)
      reasons.push({ says: `a landing goes first: ${have(landings)}`, isQueue: true });
  }
  // Not when this one waits anyway: it takes some twenty of the 5,000 questions an hour that everybody with this login shares.
  if (reasons.every((r) => r.isQueue) && (await pullWaitsElsewhere(PATIENCE_MS)))
    reasons.push({ says: "a pull request of another repository waits for a machine" });
  return reasons;
}

/** Ends when one that takes so many machines may start. Of the tries only the first of the line asks. */
export async function turn(own: string, machines?: number, say = console.log, wait = () => Bun.sleep(POLL_MS)): Promise<void> {
  let since: number | undefined; // it gives way to the queue
  let isPatient = true;
  for (let told = ""; ; await wait()) {
    const all = await why(own, machines);
    if (all.some((r) => r.isQueue)) since ??= Date.now();
    if (isPatient && since !== undefined && Date.now() - since > GIVES_WAY_MS) {
      isPatient = false;
      say(`no longer waiting for landings, after ${Math.round(GIVES_WAY_MS / 60_000)} minutes: this one stands in line with them now`);
    }
    const [reason] = all.filter((r) => isPatient || !r.isQueue);
    if (!reason) return;
    if (reason.says !== told) say(`waiting: ${reason.says}`);
    told = reason.says;
  }
}
