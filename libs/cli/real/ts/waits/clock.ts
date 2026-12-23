// The `cli` library's runtime for TypeScript (libs/cli/real/ts): the time of an app in which something waits.

import { readFileSync } from "node:fs";

/** The nanoseconds since 1970-01-01 00:00 UTC, in whole milliseconds. */
export type Clock = () => bigint;

export const MS = 1_000_000n;

export const system: Clock = () => BigInt(Date.now()) * MS;

/** A clock that a test of the app sets: a file with the milliseconds since 1970, read at each look. */
export function pretended(path: string): Clock {
  return () => {
    const text = readFileSync(path, "utf8").trim();
    if (!/^[0-9]{1,18}$/.test(text)) throw new Error(`clock ${path}: not a number of milliseconds`);
    return BigInt(text) * MS;
  };
}
