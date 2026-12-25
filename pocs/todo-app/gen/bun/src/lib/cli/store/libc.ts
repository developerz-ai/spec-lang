// The `cli` library's runtime for TypeScript (libs/cli/real/ts): the store of an app's world between runs.

import { dlopen, FFIType, type Pointer, read } from "bun:ffi";

const isMac = process.platform === "darwin";

/** From <sys/file.h> and <errno.h>: one of them has another number on macOS. */
export const LOCK_SH = 1;
export const LOCK_EX = 2;
export const LOCK_NB = 4;
export const EINTR = 4;
export const EWOULDBLOCK = isMac ? 35 : 11;

/** The C library of glibc and that of macOS, which has another name for where `errno` is. */
function open(): { flock: (fd: number, operation: number) => number; errnoAt: () => Pointer | bigint | null } {
  const flock = { args: [FFIType.i32, FFIType.i32], returns: FFIType.i32 } as const;
  const where = { args: [], returns: FFIType.ptr } as const;
  if (isMac) {
    const { symbols } = dlopen("libSystem.B.dylib", { flock, __error: where });
    return { flock: symbols.flock, errnoAt: symbols.__error };
  }
  const { symbols } = dlopen("libc.so.6", { flock, __errno_location: where });
  return { flock: symbols.flock, errnoAt: symbols.__errno_location };
}

let lib: ReturnType<typeof open> | undefined;

/** Loaded on the first lock, so help and usage errors never pay for dlopen. */
function libc(): ReturnType<typeof open> {
  lib ??= open();
  return lib;
}

/** `flock(2)`: 0, or the errno of the failure. */
export function flock(fd: number, operation: number): number {
  const c = libc();
  if (c.flock(fd, operation) === 0) return 0;
  const errno = c.errnoAt();
  if (errno === null) throw new Error("libc returned no errno location");
  return read.i32(errno, 0);
}
