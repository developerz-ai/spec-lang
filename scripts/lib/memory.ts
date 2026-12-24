// When the memory of the machine runs out, the kernel ends a process, and prefers the small services of a user's session to
// a large compiler: with one of those the whole session goes, every agent in it and the work of all.
import { writeFileSync } from "node:fs";

/** To whoever starts a build: that build and all that it starts are ended before anything else is. 1000 is the most. */
export const FIRST = 500;

/** This process and all that it starts from now on are ended first. Nothing where the system knows no such thing. */
export function goesFirst(): void {
  try {
    writeFileSync("/proc/self/oom_score_adj", String(FIRST));
  } catch {
    // No Linux, or it has a higher one already.
  }
}
