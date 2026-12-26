// What the system says of processes that run: what one and everything it started have used of the processor, which Bun says
// only at their end, how much memory they hold, and which files it has open.
import { readdirSync, readFileSync, readlinkSync } from "node:fs";

/** Linux counts processor time in hundredths of a second for whoever reads it, on every machine. */
const TICKS = 100;
/** The bytes of a page of memory. Where the system has larger ones, a process holds more than is said here. */
const PAGE = 4096;

/** `bytes`: what is in memory now; what two processes share counts for each. */
export type Usage = { seconds: number; bytes: number };

/**
 * From a line of `/proc/<pid>/stat`: the process group, the seconds that the process and its ended children used, and what
 * it holds.
 */
export function parseStat(line: string): Usage & { group: number } {
  // The name of the command comes second, in parentheses, and may hold anything. What follows starts with the state.
  const fields = line
    .slice(line.lastIndexOf(")") + 2)
    .split(" ")
    .map(Number);
  const [user = 0, system = 0, endedUser = 0, endedSystem = 0] = fields.slice(11, 15);
  return { group: fields[2] ?? 0, seconds: (user + system + endedUser + endedSystem) / TICKS, bytes: (fields[21] ?? 0) * PAGE };
}

/** What is used, by process group; undefined where the system does not say (it has no `/proc`). */
export function usedByGroup(): Map<number, Usage> | undefined {
  const used = new Map<number, Usage>();
  let pids: string[];
  try {
    pids = readdirSync("/proc").filter((name) => /^\d+$/.test(name));
  } catch {
    return undefined;
  }
  for (const pid of pids) {
    try {
      const { group, seconds, bytes } = parseStat(readFileSync(`/proc/${pid}/stat`, "utf8"));
      const others = used.get(group) ?? { seconds: 0, bytes: 0 };
      used.set(group, { seconds: others.seconds + seconds, bytes: others.bytes + bytes });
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
