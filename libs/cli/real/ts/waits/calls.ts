// The `cli` library's runtime for TypeScript (libs/cli/real/ts): the calls to the outside that this process makes. They
// go out when the turn that wrote them has let go of the lock, and are answered in a later one. libs/cli/real/README.md
// says it for every language.

import * as rt from "../../../runtime/index.ts";
import { bugOf, writeAll } from "../shell.ts";
import { makerLock } from "../store/lock.ts";
import type { StoreError } from "../store/store-error.ts";

/** How many calls of one process are out at a time. */
const MOST = 32;

/** A call of this process that is out, and its reply when it is there. No two are the same: a run may drop one and ask again. */
interface Flight {
  readonly call: rt.Outgoing;
  came?: { readonly reply: rt.Came };
}

/** The lock of a maker, or that of a store that has no room for locks. */
export class Unavailable extends Error {
  constructor(readonly error: StoreError) {
    super(error);
  }
}

export class Calls {
  /** The number of this process among those that make calls, whose lock it holds until it ends. */
  private own: bigint | undefined;
  private out: readonly Flight[] = [];
  /** Taken by the turn that has the lock, and made when it has let go. */
  private taken: readonly (() => void)[] = [];
  /** The numbers of others by whom a call is out. */
  private others: readonly bigint[] = [];
  private closed = false;

  /** `wake` is told of each reply; the next turn takes it. */
  constructor(
    private readonly path: string | undefined,
    private readonly asks: readonly rt.Ask[],
    private readonly libraries: readonly rt.Library[],
    private readonly wake: () => void,
  ) {}

  /** Whether a call of this process has no reply yet, or one that no turn has seen. */
  isOut(): boolean {
    return this.out.length > 0;
  }

  /** Whether a turn has something to do: a reply is there, or the maker of a call has died. */
  isReady(): boolean {
    if (this.out.some((f) => f.came !== undefined)) return true;
    return this.hasRoom() && this.others.some((n) => this.hasDied(n));
  }

  /** Makes no new call from here on. */
  close(): void {
    this.closed = true;
  }

  private hasRoom(): boolean {
    return !this.closed && this.out.length < MOST;
  }

  /** What a turn may change here, to be put back when it is not written. */
  undo(): () => void {
    const { out, taken, others } = this;
    return () => {
      [this.out, this.taken, this.others] = [out, taken, others];
    };
  }

  /** Gives the replies that are there to the runs that wait for them. */
  arrive<W extends rt.Machine>(live: rt.Live<W>): void {
    for (const flight of this.out) {
      if (flight.came === undefined) continue;
      // It is gone when another process has done what the run needed no reply for.
      const call = live.calls.find((c) => this.isOf(flight, c));
      if (call === undefined) continue;
      const { reply } = flight.came;
      const result = this.asks.find((a) => a.name === call.name)?.result;
      if (reply !== undefined && result?.conform(reply.value) !== undefined)
        rt.stop("E-CLAIM", `\`${call.name}\` gave a value that is not of its type`);
      live.arrive(call, reply);
    }
  }

  private isOf({ call }: Flight, c: rt.Outgoing): boolean {
    return c.by === this.own && c.task === call.task && c.number === call.number && `${c.step}` === `${call.step}`;
  }

  /** Whether a call is out that nobody makes. */
  isIdle(calls: readonly rt.Outgoing[]): boolean {
    return calls.some((c) => c.by === undefined || (c.by !== this.own && !this.lives(c.by)));
  }

  /** Takes what nobody makes, as far as there is room: this process makes it when the turn is written. */
  take<W extends rt.Machine>(live: rt.Live<W>): void {
    // A run that has taken a reply waits for it no more. One that the turn had no room for hears it in the next.
    this.out = this.out.filter((f) => live.calls.some((c) => this.isOf(f, c)));
    const known = new Map<bigint, boolean>();
    const lives = (n: bigint): boolean => {
      const is = known.get(n) ?? this.lives(n);
      known.set(n, is);
      return is;
    };
    const free = live.calls.filter((c) => {
      if (c.by === undefined) return true;
      // A process that had the number before this one is dead.
      return c.by === this.own ? !this.out.some((f) => this.isOf(f, c)) : !lives(c.by);
    });
    this.others = [...known].flatMap(([n, is]) => (is ? [n] : []));
    for (const { name, args } of free) {
      const params = this.asks.find((a) => a.name === name)?.params ?? [];
      if (params.some((p, i) => p.type.conform(args[i]) !== undefined))
        rt.stop("E-CLAIM", `\`${name}\` is asked with a value that is not of its type`);
    }
    if (this.closed || free.length === 0) return;
    this.own ??= this.newNumber();
    for (const call of free.slice(0, MOST - this.out.length)) {
      call.by = this.own;
      const key = { run: `${call.task}/${live.said(call)}/${call.step.join(".")}`, store: live.store() };
      // A copy: the world of the turn is gone when the reply comes.
      const flight: Flight = { call: { ...call } };
      this.out = [...this.out, flight];
      this.taken = [...this.taken, () => this.make(flight, key)];
    }
  }

  /** Makes what the last turn took. Whoever calls this has let go of the lock. */
  goOut(): void {
    const { taken } = this;
    this.taken = [];
    for (const make of taken) make();
  }

  private make(flight: Flight, key: rt.Key): void {
    const { name, args } = flight.call;
    const make = this.libraries.find((l) => l.calls?.[name] !== undefined)?.calls?.[name];
    if (make === undefined) throw new Error(`no library here makes the call ${name}`);
    const lost = (e: unknown): undefined => {
      writeAll(2, `error: ${name}: ${bugOf(e)}\n`);
    };
    void make(key, args)
      .catch(lost)
      .then((reply) => {
        flight.came = { reply };
        this.wake();
      });
  }

  // ---- who makes a call ----

  /** Whether the process with this number lives. */
  private lives(number: bigint): boolean {
    if (this.path === undefined) return false;
    const held = makerLock(this.path, number);
    if (held.ok) held.release();
    else if (held.error !== "contended") throw new Unavailable(held.error);
    return !held.ok;
  }

  /** The same for whoever only looks whether there is something to do: where nobody can say, it lives. */
  private hasDied(number: bigint): boolean {
    try {
      return !this.lives(number);
    } catch (e) {
      if (e instanceof Unavailable) return false;
      throw e;
    }
  }

  /** The lowest number that nobody has. Its lock is let go of when the process ends. */
  private newNumber(): bigint {
    for (let number = 1n; ; number += 1n) {
      if (this.path === undefined) return number;
      const held = makerLock(this.path, number);
      if (held.ok) return number;
      if (held.error !== "contended") throw new Unavailable(held.error);
    }
  }
}
