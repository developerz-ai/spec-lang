// Who gets the cores first where many agents work on one machine. Linux shares them by session (`man 7 sched`, autogroup),
// and every command of an agent is a session of its own: `nice` of a process says nothing between two of them.
import { existsSync, readFileSync, writeFileSync } from "node:fs";

/**
 * What a command of an agent steps back to, as a `nice` of its session, the last there is. At 10 each has a tenth of what the
 * queue's check gets, and ten of them have as much as it.
 */
export const BACK = 19;

const SESSION = "/proc/self/autogroup";

/** The `nice` of this session; nothing where the system does not share by session. */
export function sessionNice(): number | undefined {
  if (!existsSync(SESSION)) return undefined;
  const nice = readFileSync(SESSION, "utf8").match(/ nice (-?\d+)/)?.[1];
  return nice === undefined ? undefined : Number(nice);
}

/** For what everybody waits for, the check of a landing: this session takes its full share again, and no bin/slot in it gives it up. */
export async function fullShare(): Promise<void> {
  process.env.FULL_SHARE = "1";
  // The kernel takes one such change in a tenth of a second, from anybody: another may have been first.
  for (let tries = 0; tries < 20 && (sessionNice() ?? 0) > 0; tries++) {
    try {
      writeFileSync(SESSION, "0");
    } catch {
      await Bun.sleep(130);
    }
  }
}
