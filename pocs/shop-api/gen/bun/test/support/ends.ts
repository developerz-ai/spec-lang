// How the runs of a check end, and which of them speaks for it.

import * as rt from "../../src/runtime/index.ts";

/** A test step did not hold (`F-TEST`), a `@cases` row (`F-CASE`), or a law (`F-LAW`). */
export class CheckFailed extends Error {}

/** What was thrown where a run did not pass. */
export interface End {
  readonly end: unknown;
}

/** Why a check failed. Where a value may have a label it says none, and the whole message may hold one. */
export function reason(end: unknown): string {
  if (end instanceof rt.Failure) return rt.said(`ended with ${rt.failure.show(rt.failureValue(end))}`);
  return rt.said(end instanceof CheckFailed || end instanceof rt.Stop ? end.message : String(end));
}

const FAILED = 2;

/** How much an end says of its check: a failure more than a hole, a hole more than a foreign body. */
function weight({ end }: End): number {
  if (!(end instanceof rt.Blocked)) return FAILED;
  return end.code === "B-FOREIGN" ? 0 : 1;
}

/** Of the ends `run` gives for the numbers below `count` the heaviest, then the lowest. The first failure is the last. */
export function heaviest<E extends End>(count: number, run: (i: number) => E | undefined): E | undefined {
  let found: E | undefined;
  for (let i = 0; i < count && (found === undefined || weight(found) < FAILED); i++) {
    const end = run(i);
    if (end !== undefined && (found === undefined || weight(end) > weight(found))) found = end;
  }
  return found;
}
