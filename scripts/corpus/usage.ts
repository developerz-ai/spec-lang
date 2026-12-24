// What the system says of processes that run: what one and everything it started have used of the processor, which Bun says
// only at their end, and which files it has open.
import { readdirSync, readFileSync, readlinkSync } from "node:fs";

/** Linux counts processor time in hundredths of a second for whoever reads it, on every machine. */
const TICKS = 100;

/** From a line of `/proc/<pid>/stat`: the process group, and the seconds that the process and its ended children used. */
export function parseStat(line: string): { group: number; seconds: number } {
  // The name of the command comes second, in parentheses, and may hold anything. What follows starts with the state.
  const fields = line
    .slice(line.lastIndexOf(")") + 2)
    .split(" ")
    .map(Number);
  const [user = 0, system = 0, endedUser = 0, endedSystem = 0] = fields.slice(11, 15);
  return { group: fields[2] ?? 0, seconds: (user + system + endedUser + endedSystem) / TICKS };
}

/** Seconds used so far, by process group; undefined where the system does not say (it has no `/proc`). */
export function secondsByGroup(): Map<number, number> | undefined {
  const used = new Map<number, number>();
  let pids: string[];
  try {
    pids = readdirSync("/proc").filter((name) => /^\d+$/.test(name));
  } catch {
    return undefined;
  }
  for (const pid of pids) {
    try {
      const { group, seconds } = parseStat(readFileSync(`/proc/${pid}/stat`, "utf8"));
      used.set(group, (used.get(group) ?? 0) + seconds);
    } catch {
      // It ended since the directory was read.
    }
  }
  return used.size === 0 ? undefined : used;
}

/** Whether the process has the file open. */
export function hasOpen(pid: number, path: string): boolean {
  const open = `/proc/${pid}/fd`;
  try {
    return readdirSync(open).some((fd) => readlinkSync(`${open}/${fd}`) === path);
  } catch (e) {
    // It ended, or closed one of them, since the directory was read.
    if ((e as NodeJS.ErrnoException).code === "ENOENT") return false;
    throw e;
  }
}
