// The `cli` library's runtime for TypeScript (libs/cli/real/ts): the store of an app's world between runs.

import { closeSync, openSync, readdirSync, renameSync, rmSync, writeSync } from "node:fs";
import { basename, dirname } from "node:path";
import { flush } from "./libc.ts";
import { isSystemError } from "./system-error.ts";

const DEFERRED = ["SIGINT", "SIGTERM", "SIGHUP"] as const;

/** A signal that arrives during the commit waits: its handler cannot run before this synchronous code returns. */
function hold(): void {}

/** Whether this process has looked for what others left. */
let isSwept = false;

/**
 * Writes `<path>.<pid>.tmp` in the same directory, which nobody but its owner may open, flushes it, renames it over
 * `<path>`, and flushes the directory, so that the new name outlives a power cut too.
 * Returns false when any step fails. On every way out, failure, bug or signal, the store is
 * either the old bytes or the new, whole, and the tmp file is gone where it can be removed: a signal
 * is deferred until the rename is done, and the tmp file is removed in `finally` unless it was renamed.
 * Whoever calls has the lock of the store for itself.
 */
export function replaceAtomically(path: string, bytes: Uint8Array, pid: number): boolean {
  const tmp = `${path}.${pid}.tmp`;
  let renamed = false;
  let folder: number | undefined;
  if (!isSwept) sweep(path);
  isSwept = true;
  for (const signal of DEFERRED) process.on(signal, hold);
  try {
    folder = opened(dirname(path));
    // One that a killed process has left could be open to others: this is a new one.
    discard(tmp);
    const fd = openSync(tmp, "wx", 0o600);
    try {
      for (let done = 0; done < bytes.length; ) done += writeSync(fd, bytes, done);
      if (!flush(fd)) return false;
    } finally {
      closeSync(fd);
    }
    renameSync(tmp, path);
    renamed = true;
    // The store is the new one for everybody by now, so a folder that cannot be flushed is no write that failed.
    if (folder !== undefined) flush(folder);
    return true;
  } catch (e) {
    if (!isSystemError(e)) throw e;
    return false;
  } finally {
    if (!renamed) discard(tmp);
    if (folder !== undefined) closeSync(folder);
    for (const signal of DEFERRED) process.off(signal, hold);
  }
}

/**
 * Before anything is changed. One that its owner may write and not list cannot be flushed, and takes the store all the
 * same; whatever else keeps it shut, as when no more files may be open, keeps the store as it is.
 */
function opened(folder: string): number | undefined {
  try {
    return openSync(folder, "r");
  } catch (e) {
    if (isSystemError(e) && e.code === "EACCES") return undefined;
    throw e;
  }
}

/**
 * Removes what processes that were killed while they wrote this store have left beside it: all of the store, for ever.
 * Nobody who lives is writing one while the lock is held, and one whose process lives stays all the same.
 */
export function sweep(path: string): void {
  const [dir, own] = [dirname(path), `${basename(path)}.`];
  try {
    for (const name of readdirSync(dir)) {
      const pid = name.startsWith(own) ? /^([1-9][0-9]{0,8})\.tmp$/.exec(name.slice(own.length))?.[1] : undefined;
      if (pid !== undefined && isGone(Number(pid))) discard(`${dir}/${name}`);
    }
  } catch (e) {
    // A folder that nobody may list keeps them, and takes the store all the same.
    if (!isSystemError(e)) throw e;
  }
}

function isGone(pid: number): boolean {
  try {
    process.kill(pid, 0);
    return false;
  } catch (e) {
    if (!isSystemError(e)) throw e;
    return e.code === "ESRCH";
  }
}

/** Best effort: what made the file useless is what counts, and not that it stays. */
function discard(tmp: string): void {
  try {
    rmSync(tmp, { force: true });
  } catch (e) {
    if (!isSystemError(e)) throw e;
  }
}
