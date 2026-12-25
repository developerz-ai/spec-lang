// The `cli` library's runtime for TypeScript (libs/cli/real/ts): the store of an app's world between runs.

import { closeSync, constants, openSync } from "node:fs";
import { EINTR, EWOULDBLOCK, flock, LOCK_EX, LOCK_NB, LOCK_SH } from "./libc.ts";
import type { StoreError } from "./store-error.ts";
import { isSystemError } from "./system-error.ts";

export type LockMode = "shared" | "exclusive";

/** How long a command waits for the others that use the store. */
export const LOCK_WAIT_MS = 30_000;
/** The pause before the second try. Each after it is twice as long, up to `LONGEST_MS`. */
const FIRST_MS = 1;
const LONGEST_MS = 50;

export type Locked =
  | { readonly ok: true; readonly release: () => void }
  | { readonly ok: false; readonly error: StoreError };

/**
 * `flock(2)` on `<path>.lock`, created if missing and never deleted. Tries without blocking until `waitMs` has passed,
 * then `contended`; of each pause it sleeps a random part, from half to all, so that those who wait do not all try at
 * once. Closing the descriptor releases the lock.
 */
export function lock(path: string, mode: LockMode, waitMs: number = LOCK_WAIT_MS): Locked {
  let fd: number;
  try {
    fd = openSync(`${path}.lock`, constants.O_RDWR | constants.O_CREAT, 0o600);
  } catch (e) {
    if (!isSystemError(e)) throw e;
    return { ok: false, error: "unwritable" };
  }
  const operation = (mode === "shared" ? LOCK_SH : LOCK_EX) | LOCK_NB;
  const deadline = performance.now() + waitMs;
  for (let pause = FIRST_MS; ; pause = Math.min(2 * pause, LONGEST_MS)) {
    const errno = flock(fd, operation);
    if (errno === 0) return { ok: true, release: () => closeSync(fd) };
    if (errno === EINTR) continue;
    const left = deadline - performance.now();
    if (errno !== EWOULDBLOCK || left <= 0) {
      closeSync(fd);
      return { ok: false, error: errno === EWOULDBLOCK ? "contended" : "unwritable" };
    }
    Bun.sleepSync(Math.min(pause * (0.5 + Math.random() / 2), left));
  }
}

/**
 * The place of the process with this number among those that make calls to the outside, `<path>.call.<n>.lock`:
 * `contended` while one that lives has it.
 */
export function makerLock(path: string, number: bigint): Locked {
  return lock(`${path}.call.${number}`, "exclusive", 0);
}
