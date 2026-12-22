// A lock among the processes of a machine: a file that names who has it. It is no lock of the system's, which a child
// inherits and holds on to: a process that was killed has nothing any more, whatever it started.
import { linkSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname } from "node:path";

/** Since when a process runs, where the system says so: a number is given again, after a restart above all. */
function started(pid: number): string {
  try {
    const stat = readFileSync(`/proc/${pid}/stat`, "utf8");
    // The name in parentheses may hold anything; the start is the 20th field after it.
    return stat.slice(stat.lastIndexOf(")") + 2).split(" ")[19] ?? "";
  } catch {
    return "";
  }
}

/** What names a process for as long as it runs, and never another one. */
export const nameOf = (pid: number): string => `${pid} ${started(pid)}`.trim();

export function alive(name: string): boolean {
  const pid = Number(name.split(" ")[0]);
  try {
    process.kill(pid, 0);
  } catch (e) {
    if ((e as { code?: string }).code !== "EPERM") return false;
  }
  return nameOf(pid) === name;
}

function holder(path: string): string | undefined {
  try {
    return readFileSync(path, "utf8") || undefined;
  } catch {
    return undefined;
  }
}

/** Make the lock file, with this process's name in it from its first moment; false when there is one. */
function create(path: string): boolean {
  const own = `${path}.by-${process.pid}`;
  writeFileSync(own, nameOf(process.pid));
  try {
    linkSync(own, path);
    return true;
  } catch (e) {
    if ((e as { code?: string }).code !== "EEXIST") throw e;
    return false;
  } finally {
    rmSync(own, { force: true });
  }
}

/** Take the lock file at `path` when no live process has it; gives how to release it. */
export async function tryLock(path: string): Promise<(() => void) | undefined> {
  mkdirSync(dirname(path), { recursive: true });
  while (!create(path)) {
    const name = holder(path);
    if (name === undefined) continue; // released this moment
    if (alive(name)) return undefined;
    // Whoever removes a dead process's lock holds a lock on doing so, and looks again: one that comes late finds the lock
    // of the one before it, and leaves it.
    const release = await lock(`${path}.of-${name.replace(" ", "-")}`, () => {});
    if (holder(path) === name) rmSync(path);
    release();
  }
  return () => rmSync(path, { force: true });
}

/** Take the lock file at `path`, waiting while a live process has it; gives how to release it. */
export async function lock(path: string, onWait: (pid: number) => void): Promise<() => void> {
  for (let told = false; ; told = true) {
    const release = await tryLock(path);
    if (release) return release;
    const pid = Number(holder(path)?.split(" ")[0]);
    if (!told && pid) onWait(pid);
    await Bun.sleep(200);
  }
}
