// The spec-lang runtime of the TypeScript printer: `Atomic[T]`, which is the value it holds where one thread runs.

import { fail } from "./failure.ts";

/** What is there after `p.replace_if(old, now, o)`; `Changed` where `old` is not there. */
export function replaceIf<T extends bigint | boolean>(there: T, old: T, now: T): T {
  return there === old ? now : fail("Changed");
}
