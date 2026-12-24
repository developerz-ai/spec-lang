// The processes a test has started, and those that these started.

/** Every process that comes from one, at any depth. */
export function descendants(of: number): number[] {
  const rows = Bun.spawnSync(["ps", "-eo", "pid=,ppid="]).stdout.toString().trim().split("\n");
  const parents = rows.map((row) => row.trim().split(/\s+/).map(Number));
  const below = (pid: number): number[] => parents.flatMap(([own = 0, parent]) => (parent === pid ? [own, ...below(own)] : []));
  return below(of);
}

function isAlive(pid: number): boolean {
  try {
    return process.kill(pid, 0);
  } catch {
    return false;
  }
}

/** Wait until none of them lives any more; an error that names those which do when the time is over. */
export async function ended(pids: number[], ms: number): Promise<void> {
  const until = performance.now() + ms;
  while (pids.some(isAlive)) {
    if (performance.now() > until) throw new Error(`still there after ${ms} ms: ${pids.filter(isAlive).join(", ")}`);
    await Bun.sleep(20);
  }
}
