// The `slow` library's runtime for TypeScript (src/libs/slow/real/ts): somebody who takes their time.

import { appendFileSync } from "node:fs";
import type * as rt from "../../runtime/index.ts";

/** A call that says how long it takes, and below zero that it is lost. */
async function after<T>(name: string, { run }: rt.Key, ms: bigint, asked: string, answer: () => T): Promise<rt.Came> {
  log(`ask ${name} ${run} ${ms} ${asked}\n`);
  await Bun.sleep(Number(ms < 0n ? -ms : ms));
  log(`end ${name} ${run}\n`);
  return ms < 0n ? undefined : { value: answer() };
}

/** A line of its own, whoever else writes at the time. */
function log(line: string): void {
  const path = process.env.SLOW_LOG;
  if (path !== undefined) appendFileSync(path, line);
}

export const slow: rt.Library = {
  name: "slow",
  calls: {
    "slow.say": (key, [word, ms]) => after("slow.say", key, ms as bigint, word as string, () => `${word}!`),
    "slow.count": (key, [words, ms]) => {
      const all = words as readonly string[];
      const counted = { words: BigInt(all.length), letters: BigInt(all.reduce((n, w) => n + [...w].length, 0)) };
      return after("slow.count", key, ms as bigint, all.join(" "), () => counted);
    },
  },
};
