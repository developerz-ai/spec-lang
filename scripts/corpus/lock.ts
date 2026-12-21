// One corpus run at a time builds in a target's project. Two that wrote the same files at once would each judge the
// other's program, and remember the answer.
import { linkSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname } from "node:path";

const alive = (pid: number): boolean => {
  try {
    process.kill(pid, 0);
    return true;
  } catch (e) {
    return (e as { code?: string }).code === "EPERM";
  }
};

function holder(path: string): number | undefined {
  try {
    return Number(readFileSync(path, "utf8")) || undefined;
  } catch {
    return undefined;
  }
}

/** Make the lock file, with this process's number in it from its first moment; false when there is one. */
function create(path: string): boolean {
  const own = `${path}.by-${process.pid}`;
  writeFileSync(own, String(process.pid));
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

/** Take the lock file at `path`, waiting while a live process has it; gives how to release it. */
export async function lock(path: string, onWait: (pid: number) => void): Promise<() => void> {
  mkdirSync(dirname(path), { recursive: true });
  let told = false;
  while (!create(path)) {
    const pid = holder(path);
    if (pid !== undefined && !alive(pid)) {
      // Whoever removes a dead process's lock holds a lock on doing so, and looks again: a waiter that comes late finds
      // the lock of the one before it, and leaves it.
      const release = await lock(`${path}.of-${pid}`, onWait);
      if (holder(path) === pid) rmSync(path);
      release();
      continue;
    }
    if (pid !== undefined && !told) onWait(pid);
    told = pid !== undefined;
    await Bun.sleep(200);
  }
  return () => rmSync(path, { force: true });
}
