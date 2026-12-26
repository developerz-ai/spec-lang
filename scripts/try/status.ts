// Who asks GitHub what now, and how the last ones ended: for whoever else waits for its machines, or has lost sight of a try.
import { existsSync, readFileSync, readlinkSync } from "node:fs";
import { basename } from "node:path";
import { alive } from "../lib/lock.ts";
import { A_ROUND, type Job, jobs, type Run, runs } from "./github.ts";
import { waiting } from "./line.ts";

/** So many that have ended are named. */
const ENDED = 8;

const short = (all: string[]): string => `${all.slice(0, 3).join(", ")}${all.length > 3 ? ` and ${all.length - 3} more` : ""}`;

/** What a process tries, as far as the system says: its --name, else its folder. */
function nameOf(pid = ""): string {
  try {
    const args = readFileSync(`/proc/${pid}/cmdline`, "utf8").split("\0");
    return args.find((_, i) => args[i - 1] === "--name") ?? basename(readlinkSync(`/proc/${pid}/cwd`));
  } catch {
    return `process ${pid}`;
  }
}

function said(run: Run, all: Job[]): string {
  const over = all.filter((j) => j.status === "completed");
  const red = over.filter((j) => j.conclusion === "failure" || j.conclusion === "timed_out").map((j) => j.name);
  const since = Math.round((Date.now() - Math.min(Date.now(), ...all.map((j) => j.since))) / 60_000);
  return `${run.branch}: ${since} min, ${over.length} of ${all.length} jobs${red.length > 0 ? `, red: ${short(red)}` : ""}   ${run.url}`;
}

/** Those who wait for their turn on this machine, the first first: who has the lock at `path` asks for the others too. */
function inLine(path: string): string[] {
  const holder = existsSync(path) ? readFileSync(path, "utf8") : "";
  const minutes = (since: number): string => `${Math.max(0, Math.round((Date.now() - since) / 60_000))} min`;
  const next = alive(holder) ? [`${nameOf(holder.split(" ")[0])}: next, once there are machines`] : [];
  const others = waiting(path).map((place) => place.split("-") as [string, string]);
  return [...next, ...others.map(([at, pid]) => `${nameOf(pid)}: in line for ${minutes(Number(at))}`)];
}

/** A line for each try that runs, waits or has ended; `path`: the lock that they stand in front of. */
export async function status(path: string): Promise<string[]> {
  const all = (await Promise.all([runs("ci.yml", A_ROUND), runs("release.yml", A_ROUND)])).flat();
  const tries = all.filter((r) => r.branch.startsWith("try/")).sort((a, b) => b.id - a.id);
  const open = await Promise.all(tries.filter((r) => !r.done).map(async (r) => said(r, await jobs(r.id, A_ROUND))));
  const ended = tries.filter((r) => r.done).slice(0, ENDED);
  return [...open, ...inLine(path), ...ended.map((r) => `${r.branch}: ${r.conclusion}   ${r.url}`)];
}
