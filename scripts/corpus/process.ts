// Running a command and knowing what it cost. A command that gives no answer is killed with everything it started.
import { ROOT } from "../lib/files.ts";

/** Seconds: `cpu` adds up every process the command waited for, and hardly moves with what else the machine does. */
export type Cost = { wall: number; cpu: number };
export type Ran = { code: number; out: string; err: string; cost: Cost };

/** A build may take this long, and any other command this long; past it the command has no answer (seconds). */
export const BUILD_LIMIT = 900;
export const RUN_LIMIT = 180;

const running = new Set<number>();
const end = (pid: number): void => {
  try {
    process.kill(-pid, "SIGKILL");
  } catch {
    // It ended by itself a moment ago.
  }
};

/** End every command that still runs: they are not in this process's group, so an interrupt does not reach them. */
export const endAll = (): void => running.forEach(end);

/** Run a command to its end, or for `limit` seconds: then its exit code is 124 and its last error line says so. */
export async function capture(command: string[], limit = RUN_LIMIT, env: Record<string, string> = {}): Promise<Ran> {
  const began = performance.now();
  // Its own process group, so that the limit also ends the workers and the shells a runner starts.
  const child = Bun.spawn(command, {
    cwd: ROOT,
    env: { ...process.env, ...env },
    stdin: "ignore",
    stdout: "pipe",
    stderr: "pipe",
    detached: true,
  });
  running.add(child.pid);
  let late = false;
  const timer = setTimeout(() => {
    late = true;
    end(child.pid);
  }, limit * 1000);
  const [out, err, code] = await Promise.all([new Response(child.stdout).text(), new Response(child.stderr).text(), child.exited]);
  clearTimeout(timer);
  running.delete(child.pid);
  const cost = { wall: (performance.now() - began) / 1000, cpu: Number(child.resourceUsage()?.cpuTime.total ?? 0) / 1e6 };
  if (late) return { code: 124, out, err: `${err}\nno answer in ${limit} s`.trimStart(), cost };
  return { code, out, err, cost };
}
