// The `http` library's runtime for TypeScript (libs/http/real/ts): between the requests and the world. A question is
// answered at once, a call waits for the next turn, and every call of a turn has its answer after the one write.

import type * as rt from "../../runtime/index.ts";
import type { StoreError } from "../cli/store/store-error.ts";
import { PAUSE_MS } from "../cli/waits/main.ts";
import type { Sender } from "../cli/waits/sender.ts";
import type { Call, Left, Turns } from "../cli/waits/turn.ts";
import { type Answer, unstored, wrong } from "./answer.ts";

/** A call that somebody waits for. */
export interface Waiting<W extends rt.Machine> extends Call<W> {
  /** What it came to, when a turn made it. */
  answer: Answer | undefined;
}

/** How long a call waits for a store that another process has. */
const PATIENCE_MS = 10_000;
/** So many calls are written at once. */
const TOGETHER = 256;
/** The longest pause between two tries of a lock. */
const LONGEST_MS = 50;

/** After a turn that did nothing. */
const NOTHING: Left = { more: true, next: undefined, lines: [], fell: 0, since: undefined };

interface Entry<W extends rt.Machine> {
  readonly call: Waiting<W>;
  readonly answered: (answer: Answer) => void;
  readonly since: number;
}

export class Desk<W extends rt.Machine, V> {
  private waiting: Entry<W>[] = [];
  /** Ends the pause of whoever makes the turns. */
  private wake: () => void = () => {};

  constructor(
    private readonly turns: Turns<W, V>,
    private readonly sender: Sender<W, V>,
  ) {}

  /** Something is there for a turn that no call waits for: a reply from the outside. */
  readonly ring = (): void => this.wake();

  get isEmpty(): boolean {
    return this.waiting.length === 0;
  }

  ask(call: Waiting<W>): Promise<Answer> {
    if (call.reads) {
      const looked = this.turns.look(call, true);
      // Something is due first, or another process has the store: then it waits like any other.
      if (looked.ok && looked.value !== undefined && call.answer !== undefined) return Promise.resolve(call.answer);
      call.answer = undefined;
    }
    return new Promise((answered) => {
      this.waiting.push({ call, answered, since: performance.now() });
      this.wake();
    });
  }

  /** Until a call is there, the time is over, or somebody ends it. */
  pause(ms: number, stopped: Promise<void>): Promise<void> {
    if (!this.isEmpty) return Promise.resolve();
    const woken = new Promise<void>((resolve) => {
      this.wake = resolve;
    });
    return Promise.race([woken, Bun.sleep(ms), stopped]);
  }

  /**
   * The first turn, before anybody asks: for it the server waits however long another process has the store. Nothing is left:
   * it was told to end meanwhile.
   */
  async first(
    isTold: () => boolean,
  ): Promise<
    { readonly ok: true; readonly left: Left | undefined } | { readonly ok: false; readonly error: StoreError }
  > {
    while (!isTold()) {
      const left = this.sender.turn([]);
      if (left.ok) return { ok: true, left: left.value };
      // It is tried again when it listens: whoever asks for no write has an answer.
      if (left.error === "unwritable") return { ok: true, left: NOTHING };
      if (left.error !== "contended") return left;
      await Bun.sleep(1 + Math.random() * LONGEST_MS);
    }
    return { ok: true, left: undefined };
  }

  /** One turn with the calls that wait; the error is one that the server cannot live with. */
  async turn(): Promise<
    { readonly ok: true; readonly left: Left } | { readonly ok: false; readonly error: StoreError }
  > {
    const entries = this.waiting.splice(0, TOGETHER);
    const left = this.sender.turn(entries.map((e) => e.call));
    if (left.ok) {
      for (const e of entries) this.settle(e);
      return { ok: true, left: left.value };
    }
    if (left.error === "contended") return this.again(entries);
    if (entries.length === 0) {
      if (left.error !== "unwritable") return { ok: false, error: left.error };
      await Bun.sleep(PAUSE_MS);
      return { ok: true, left: NOTHING };
    }
    if (left.error === "full" && entries.length > 1) return this.oneByOne(entries);
    for (const { answered } of entries) answered(unstored(left.error));
    return left.error === "full" || left.error === "unwritable" ? this.turn() : { ok: false, error: left.error };
  }

  /** The turn had no room for a call that has no answer: it is the first of the next. */
  private settle(e: Entry<W>): void {
    const { answer } = e.call;
    if (answer === undefined) this.waiting.unshift(e);
    else e.answered(answer);
  }

  /** Nothing was done. Whoever has waited too long is told. */
  private async again(entries: readonly Entry<W>[]): Promise<{ ok: true; left: Left }> {
    const late = performance.now() - PATIENCE_MS;
    this.waiting.unshift(...entries.filter((e) => e.since > late));
    for (const { answered } of entries.filter((e) => e.since <= late)) answered(unstored("contended"));
    await Bun.sleep(1 + Math.random() * LONGEST_MS);
    return { ok: true, left: NOTHING };
  }

  /** One of them does not fit into the store, and the others do. */
  private oneByOne(entries: readonly Entry<W>[]): { ok: true; left: Left } | { ok: false; error: StoreError } {
    let last: Left | undefined;
    for (const e of entries) {
      // What it came to in the turn that was not written.
      e.call.answer = undefined;
      const left = this.sender.turn([e.call]);
      if (left.ok) {
        this.settle(e);
        last = left.value;
      } else if (left.error === "contended") this.waiting.push(e);
      else e.answered(unstored(left.error));
    }
    return { ok: true, left: last ?? NOTHING };
  }
}

/** What a stop is answered with: nothing of it was done, and nobody is told more than that. */
export const STOPPED: Answer = wrong(500, "Stopped");
