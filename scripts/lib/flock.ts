// The lock of the system that other programs take on a file, cargo among them: it goes when the process does, or on release.
// Ours among ourselves is lock.ts.
import { dlopen, FFIType } from "bun:ffi";
import { closeSync, openSync } from "node:fs";

const [EXCLUSIVE, AT_ONCE] = [2, 4];
const libc = process.platform === "darwin" ? "libSystem.B.dylib" : "libc.so.6";
const system = dlopen(libc, { flock: { args: [FFIType.i32, FFIType.i32], returns: FFIType.i32 } });

/** Takes the file for this process alone, if nobody has it; gives how to release it. The file is made when there is none. */
export function takeFile(path: string): (() => void) | undefined {
  const fd = openSync(path, "a");
  if (system.symbols.flock(fd, EXCLUSIVE | AT_ONCE) === 0) return () => closeSync(fd);
  closeSync(fd);
  return undefined;
}
