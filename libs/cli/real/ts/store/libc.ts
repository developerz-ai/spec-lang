// The `cli` library's runtime for TypeScript (libs/cli/real/ts): the store of an app's world between runs.

import { dlopen, FFIType, type Pointer, read } from "bun:ffi";

const isMac = process.platform === "darwin";

/** From <sys/file.h> and <errno.h>: one of them has another number on macOS. */
export const LOCK_SH = 1;
export const LOCK_EX = 2;
export const LOCK_NB = 4;
export const EINTR = 4;
export const EWOULDBLOCK = isMac ? 35 : 11;
/** From <fcntl.h> and <errno.h> of macOS. */
const F_FULLFSYNC = 51;
const ENOTSUP = 45;

interface Libc {
  flock(fd: number, operation: number): number;
  /** It takes more for other commands than for the one that is given here. */
  fcntl(fd: number, command: number): number;
  fsync(fd: number): number;
  errnoAt(): Pointer | bigint | null;
}

/** The C library of glibc and that of macOS, which has another name for where `errno` is. */
function open(): Libc {
  const two = { args: [FFIType.i32, FFIType.i32], returns: FFIType.i32 } as const;
  const calls = { flock: two, fcntl: two, fsync: { args: [FFIType.i32], returns: FFIType.i32 } } as const;
  const where = { args: [], returns: FFIType.ptr } as const;
  if (isMac) {
    const { __error: errnoAt, ...symbols } = dlopen("libSystem.B.dylib", { ...calls, __error: where }).symbols;
    return { ...symbols, errnoAt };
  }
  const { __errno_location: errnoAt, ...symbols } = dlopen("libc.so.6", { ...calls, __errno_location: where }).symbols;
  return { ...symbols, errnoAt };
}

let lib: Libc | undefined;

/** Loaded on the first lock, so help and usage errors never pay for dlopen. */
function libc(): Libc {
  lib ??= open();
  return lib;
}

/** What a call came to: 0, or the errno of the failure. */
function errnoOf(result: number): number {
  if (result !== -1) return 0;
  const errno = libc().errnoAt();
  if (errno === null) throw new Error("libc returned no errno location");
  return read.i32(errno, 0);
}

/** `flock(2)`: 0, or the errno of the failure. */
export function flock(fd: number, operation: number): number {
  return errnoOf(libc().flock(fd, operation));
}

/**
 * Whether the bytes are on the disk. On macOS `fsync(2)` leaves them in a memory of the disk, and only `F_FULLFSYNC` asks
 * for more; a file system that does not know that, as a network share, has `fsync` alone.
 */
export function flush(fd: number): boolean {
  const { fcntl, fsync } = libc();
  let errno = EINTR;
  while (errno === EINTR) errno = errnoOf(isMac ? fcntl(fd, F_FULLFSYNC) : fsync(fd));
  return errno === 0 || (isMac && errno === ENOTSUP && fsync(fd) === 0);
}
