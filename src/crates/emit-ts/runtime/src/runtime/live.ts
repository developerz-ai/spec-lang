// The spec-lang runtime of the TypeScript printer: the world of an app in which something waits. The time is the
// system's, chance too, and of what may run next the first does.

import type { Attempt } from "./attempt.ts";
import type { Range } from "./collections.ts";
import { stop } from "./failure.ts";
import { Engine, type Kernel } from "./kernel.ts";
import type { StateInfo } from "./program.ts";
import type { Machine, RuleInfo } from "./world.ts";

/** What of an app waits, and what its store keeps of that. */
export interface Waits<W> {
  /** Without one the program only keeps replies. */
  readonly kernel: Kernel<W> | undefined;
  /** Something can fall due. */
  readonly falls: boolean;
  readonly tasks: readonly TaskBody<W>[];
  /** The states of the module `kernel`, by name. */
  readonly states: readonly StateInfo<W>[];
}

/** A task, by name: a run finishes on the body it began with. */
export interface TaskBody<W> {
  readonly task: string;
  /** The hash of what a pass over a run evaluates by itself. */
  readonly body: string;
  /** The numbers of the runs that live. */
  living(w: W): readonly bigint[];
}

/** What one step was: something that was ready, or something that fell due. */
export type Did = "ran" | "fell";

export class Live<W extends Machine> extends Engine<W> {
  protected pick(): number {
    return 0;
  }

  randomInt(range: Range): bigint {
    const last = range.inclusive ? range.hi : range.hi - 1n;
    if (last < range.lo) stop("E-CLAIM", "a number of an empty range");
    return range.lo + (this.twoWords() % (last - range.lo + 1n));
  }

  randomToken(): string {
    return this.twoWords().toString(16).padStart(32, "0");
  }

  private twoWords(): bigint {
    const [high = 0n, low = 0n] = crypto.getRandomValues(new BigUint64Array(2));
    return (high << 64n) | low;
  }

  /** The world begins: whatever is in it is where it is since `now`, and no timer was due before. */
  start(now: bigint): void {
    const [seed = 0] = crypto.getRandomValues(new Uint32Array(1));
    this.count("seed", () => BigInt(seed));
    this.reach(now);
    for (const p of this.kernel.placed) p.settle(this.w, now);
  }

  /** It is `now`: nothing is due before. */
  reach(now: bigint): void {
    this.kernel.set(this.w, now);
  }

  /** When the next thing falls due. */
  next(): bigint | undefined {
    return this.due()[0]?.at;
  }

  /** Whether `advance` would do something. */
  busy(until: bigint): boolean {
    return this.kernel.ready(this.w).length > 0 || (this.next() ?? until + 1n) <= until;
  }

  /** Does the first thing that is ready, else the first that is due at `until` or before. */
  advance(until: bigint): Did | undefined {
    const [turn] = this.kernel.ready(this.w);
    if (turn !== undefined) {
      this.perform(turn);
      return "ran";
    }
    const [due] = this.due();
    if (due === undefined || due.at > until) return undefined;
    this.fall(due);
    return "fell";
  }

  /** A call of a rule by the app's user. */
  call(rule: RuleInfo<W>, args: readonly unknown[]): Attempt<unknown> {
    return this.outside(rule, args);
  }
}
