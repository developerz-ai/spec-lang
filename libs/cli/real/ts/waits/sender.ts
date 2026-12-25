// The `cli` library's runtime for TypeScript (libs/cli/real/ts): who sends the lines of what waits. They are in the
// store until they were sent, and one process sends at a time: none is lost, and one comes twice only when its sender
// is killed between the two.

import type * as rt from "../../../runtime/index.ts";
import { writeAll } from "../shell.ts";
import { LOCK_WAIT_MS, lock } from "../store/lock.ts";
import type { Session } from "../store/session.ts";
import type { Call, Left, Turns } from "./turn.ts";

/** How long it tries for the place before it looks whether it is told to end. */
const TRY_MS = 200;

export class Sender<W extends rt.Machine, V> {
  /** Lets go of `<path>.out.lock`; undefined while another process has it. */
  private release: (() => void) | undefined;
  private stays = false;
  /** So many of the kept lines, the first, were sent and are there still, for the store took no write. */
  private said = 0;

  constructor(
    private readonly path: string | undefined,
    private readonly turns: Turns<W, V>,
  ) {}

  /** For as long as the process lives. Whoever is told to end while it waits for the place goes without it. */
  async stay(isTold: () => boolean): Promise<Session<undefined>> {
    this.stays = true;
    const end = performance.now() + LOCK_WAIT_MS;
    while (this.path !== undefined && this.release === undefined && !isTold()) {
      const held = lock(`${this.path}.out`, "exclusive", TRY_MS);
      if (held.ok) this.release = held.release;
      else if (held.error !== "contended" || performance.now() >= end) return held;
      // A signal is heard between two tries.
      await Bun.sleep(0);
    }
    return { ok: true, value: undefined };
  }

  /**
   * A turn of the app, which takes out what was said and is there still; it is the sender after it when there is something
   * to send and nobody else is.
   */
  turn(calls: readonly Call<W>[]): Session<Left> {
    const left = this.turns.take(calls, this.said, ({ lines }) => {
      if (this.path === undefined || this.release !== undefined || lines.length === 0) return;
      const held = lock(`${this.path}.out`, "exclusive", 0);
      if (held.ok) this.release = held.release;
    });
    if (left.ok) this.said = 0;
    return left;
  }

  /**
   * Sends what the last turn left, and what others left meanwhile, unless another process does. Whoever stays is given
   * what the store did not let go of, and comes with it again.
   */
  send(lines: readonly string[]): Session<readonly string[]> {
    if (this.path !== undefined && this.release === undefined) return { ok: true, value: [] };
    let rest = lines;
    while (rest.length > 0) {
      const text = rest.slice(this.said).map((l) => `${l}\n`);
      writeAll(1, text.join(""));
      this.said = rest.length;
      const left = this.sent(rest.length);
      if (!left.ok) {
        const isLater = left.error === "unwritable" || left.error === "contended";
        return isLater && this.stays ? { ok: true, value: rest } : left;
      }
      this.said = 0;
      rest = left.value;
    }
    return { ok: true, value: rest };
  }

  /**
   * Whoever stayed and was told to end takes out what was said and is there still. For that it waits as long as a command
   * does; after it, or where the store takes no write, the next one says it again.
   */
  finish(): void {
    if (this.said === 0) return;
    this.turns.waitFor(LOCK_WAIT_MS);
    if (this.turns.sent(this.said, () => {}).ok) this.said = 0;
  }

  /** Takes the lines out that were sent; those that are left. */
  private sent(count: number): Session<readonly string[]> {
    while (true) {
      const left = this.turns.sent(count, ({ lines }) => {
        // Under the store's lock: whoever leaves a line after this finds the place free.
        if (lines.length > 0 || this.stays) return;
        this.release?.();
        this.release = undefined;
      });
      if (left.ok) return { ok: true, value: left.value.lines };
      // They were sent, so they have to go, however long others are at the store. Whoever stays has more to do meanwhile.
      if (left.error !== "contended" || this.stays) return left;
    }
  }
}
