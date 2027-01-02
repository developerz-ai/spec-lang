// When a try may start: GitHub's machines are shared, with others of the organisation too.
import { POLL_MS } from "../pr/gh.ts";
import { A_ROUND, hasWaited, jobs, pullWaitsElsewhere, runs } from "./github.ts";

/**
 * GitHub runs 60 jobs of an organisation at once, for all its repositories. Tries together get this many, less what the other
 * runs of this one take, and give way for a while to landings and to pull requests that wait. The queue's runs, which every
 * agent waits for, give way to pull requests alone, and for less.
 */
export const MACHINES = 31;
/** A whole gate: the first jobs, and ten at once of each of its two kinds, which ci.yml sees to. */
export const WHOLE = 22;
/** What a rehearsal of a release takes at once. */
export const RELEASE = 11;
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

/** Those that go first, each for a while. */
type First = "landings" | "pull requests";
/**
 * So long, 15 minutes, a try gives way: a run of the queue takes less, but one comes after the other, and pull requests of others
 * can have all machines for hours. A run of the queue gives way for 5. Then each stands in GitHub's own line, which serves who came first.
 */
const [A_TRY_MS, A_LANDING_MS] = [30 * POLL_MS, 10 * POLL_MS];

type Reason = { says: string; to?: First };

/**
 * Why no try that takes so many machines may start now, nothing when one may; of a run of the queue nobody asks how many.
 * `over`: those it has given way to for long enough.
 */
async function why(own: string, over: Set<First>, machines?: number): Promise<Reason[]> {
  const [tries, landings]: [string[], string[]] = [[], []];
  const reasons: Reason[] = [];
  let [taken, byLandings] = [0, 0];
  for (const r of (await runs("ci.yml", A_ROUND)).filter((r) => !r.done && r.branch !== own)) {
    const isTry = r.branch.startsWith("try/");
    if (isTry && machines === undefined) continue;
    const all = await jobs(r.id, A_ROUND);
    const open = all.filter((j) => j.status !== "completed");
    // Of another try that says nothing: ci.yml holds its jobs back, and GitHub calls those queued too.
    const waits = (!isTry || isQueue(r.branch)) && open.some((j) => hasWaited(j, PATIENCE_MS));
    if (!isTry && waits) reasons.push({ says: `jobs of ${r.branch} wait for a machine`, to: "pull requests" });
    // The first job says which others there are.
    const takes = all.some((j) => j.name === "scope" && j.status === "completed") ? open.length : WHOLE;
    if (isQueue(r.branch)) {
      landings.push(r.branch);
      byLandings += takes;
      if (waits) reasons.push({ says: `a landing goes first, and jobs of ${r.branch} wait for a machine`, to: "landings" });
    } else {
      taken += takes;
      if (isTry) tries.push(r.branch);
    }
  }
  if (machines !== undefined) {
    const have = (branches: string[]): string => `${branches.join(", ")} ${branches.length > 1 ? "have" : "has"} the machines`;
    if (tries.length > 0 && taken + machines > MACHINES) reasons.push({ says: have(tries) });
    else if (landings.length > 0 && taken + byLandings + machines > MACHINES)
      reasons.push({ says: `a landing goes first: ${have(landings)}`, to: "landings" });
  }
  // Not when this one waits anyway: it takes some twenty of the 5,000 questions an hour that everybody with this login shares.
  if (!over.has("pull requests") && reasons.every(({ to }) => to !== undefined) && (await pullWaitsElsewhere(PATIENCE_MS)))
    reasons.push({ says: "pull requests of other repositories wait for a machine", to: "pull requests" });
  return reasons.filter(({ to }) => to === undefined || !over.has(to));
}

/** `hears`: why it waits now, and nothing once it no longer does; `rests` lies between two questions. */
type Waiting = { say?: (text: string) => void; hears?: (why?: string) => void; rests?: () => Promise<void> };

/** Ends when one that takes so many machines may start, or one of the queue, which names none. Of the tries only the first of the line asks. */
export async function turn(own: string, machines?: number, waiting: Waiting = {}): Promise<void> {
  const { say = console.log, hears, rests = () => Bun.sleep(POLL_MS) } = waiting;
  const patience = machines === undefined ? A_LANDING_MS : A_TRY_MS;
  const since = new Map<First, number>();
  const over = new Set<First>();
  for (let told: string | undefined; ; await rests()) {
    for (const [to, at] of since) {
      if (over.has(to) || Date.now() - at <= patience) continue;
      over.add(to);
      say(`no longer waiting for ${to}, after ${Math.round(patience / 60_000)} minutes: this one stands in line with them now`);
    }
    const all = await why(own, over, machines);
    for (const { to } of all) if (to && !since.has(to)) since.set(to, Date.now());
    const says = all[0]?.says;
    if (says !== told) hears?.(says);
    if (says === undefined) return;
    if (says !== told) say(`waiting: ${says}`);
    told = says;
  }
}
