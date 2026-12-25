// The `cli` library's runtime for TypeScript (libs/cli/real/ts): a turn of an app in which something waits. One hold of
// the store's lock, some commits, one write; killed before the write, nothing of it happened. The calls to the outside
// that it came to go out when it has let go.

import { statSync } from "node:fs";
import * as rt from "../../../runtime/index.ts";
import { Out } from "../out.ts";
import { bugOf, toLog } from "../shell.ts";
import { LOCK_WAIT_MS, type LockMode, lock } from "../store/lock.ts";
import { load, type Session, save } from "../store/session.ts";
import type { StoreError } from "../store/store-error.ts";
import { isSystemError } from "../store/system-error.ts";
import { Calls, Unavailable } from "./calls.ts";
import { type Clock, MS } from "./clock.ts";
import { beside, formOf, type Kept } from "./form.ts";

/** How much one turn does: whoever waits for the lock has it soon. */
const MOST = 10_000;

/** How long the store may be behind when nothing but the time changed: that will be done again, the same. */
const BEHIND = 60_000n * MS;

/** What somebody outside asks of the world, and has the answer of when the turn is written. */
export interface Call<W extends rt.Machine> {
  /** It changes nothing. */
  readonly reads: boolean;
  /** Makes it, in the world of a turn; a refusal undoes itself. Once more in the next turn, if this one is not written. */
  make(w: W, live: rt.Live<W> | undefined): void;
  /** The lines of its own rule. Without this they are sent like those of what waits. */
  said?(lines: string): void;
  /**
   * The program stopped with this code, in it or in what it made ready, and the world is as before it. Whatever else is
   * thrown there is a stop too, `E-RUNTIME`. Without this either ends the app.
   */
  stopped?(code: string): void;
}

/** A call that the user of a shell makes: its reply when a turn got to it, and its lines, which are the answer to it. */
export class Command<W extends rt.Machine> implements Call<W> {
  reply: rt.Reply | undefined;
  answer = "";

  constructor(
    private readonly rule: rt.RuleInfo<W>,
    private readonly values: readonly unknown[],
  ) {}

  get reads(): boolean {
    return this.rule.reads;
  }

  make(w: W, live: rt.Live<W> | undefined): void {
    this.reply = replyOf(this.rule, this.values, w, live);
  }

  said(lines: string): void {
    this.answer = lines;
  }
}

/** The reply of a rule that is called from outside, through the engine where there is one. */
export function replyOf<W extends rt.Machine>(
  rule: rt.RuleInfo<W>,
  values: readonly unknown[],
  w: W,
  live: rt.Live<W> | undefined,
): rt.Reply {
  return live === undefined ? rt.reply(rule, w, values) : rt.replied(rule, live.call(rule, values));
}

/** What a turn leaves. */
export interface Left {
  /** Something is ready or due that this turn had no room for. */
  readonly more: boolean;
  /** When the next thing falls due. */
  readonly next: bigint | undefined;
  /** The lines that nobody has sent yet, the first first. */
  readonly lines: readonly string[];
  /** How many things fell due in it, and when the first of them was. */
  readonly fell: number;
  readonly since: bigint | undefined;
}

/** What a turn needs of an app. */
export interface App<W extends rt.Machine, V> {
  readonly program: rt.Program<W, V>;
  readonly manifest: rt.App<W>;
  readonly libraries: readonly rt.Library[];
  readonly waits: rt.Waits<W>;
  /** Where the store is; without one the world lives as long as the process. */
  readonly path: string | undefined;
  readonly clock: Clock;
}

/** The world of a turn. */
class Held<W extends rt.Machine, V> implements Kept {
  readonly out = new Out();
  readonly w: W;
  readonly live: rt.Live<W> | undefined;
  lines: readonly string[] = [];
  begins = true;

  constructor(app: App<W, V>) {
    this.w = app.program.world({ ...rt.realHandlers(app.program, app.libraries), out: this.out });
    const { kernel } = app.waits;
    if (kernel === undefined) return;
    this.live = new rt.Live(this.w, kernel);
    (this.w as W & { engine: rt.Live<W> }).engine = this.live;
  }

  /** What was said since the last look is kept until somebody has sent it. */
  keepLines(): void {
    this.lines = [...this.lines, ...this.out.drain()];
  }
}

/** The world as the last turn left it, and what the store holds of it. */
interface Known<W extends rt.Machine, V> {
  readonly held: Held<W, V>;
  /** The bytes of the store; undefined where there was none. */
  readonly bytes: Uint8Array | undefined;
  /** The time in them. */
  readonly at: bigint;
  /** What a turn can change beside the time, as they have it. */
  readonly beside: string | undefined;
}

export class Turns<W extends rt.Machine, V> {
  /** Of an app without a store the only one there is; else good as long as the file is the one it was. */
  private known: Known<W, V> | undefined;
  /** What the file was when the last turn let go of it. */
  private mark = "";
  readonly calls: Calls;

  /**
   * `wake` is told of each reply from the outside, which the next turn takes. `patience`: how many milliseconds a turn
   * waits for others that use the store.
   */
  constructor(
    private readonly app: App<W, V>,
    wake: () => void,
    private patience: number = LOCK_WAIT_MS,
  ) {
    this.calls = new Calls(app.path, app.waits.asks, app.libraries, wake);
  }

  /**
   * Takes out so many lines that were said, then does what is due, then what the replies make ready, then each of `calls`
   * with what that makes ready. `last` runs before the lock is let go, and is told what is left. What it takes of the calls
   * to the outside is made by `calls.goOut()`.
   */
  take(calls: readonly Call<W>[], said: number, last: (left: Left) => void): Session<Left> {
    return this.hold("exclusive", (held) => {
      const now = this.now(held);
      held.lines = held.lines.slice(said);
      const left = this.perform(held, now, calls);
      return { write: true, value: left, last: () => last(left) };
    });
  }

  /** From here on a turn waits so many milliseconds for others that use the store. */
  waitFor(ms: number): void {
    this.patience = ms;
  }

  /** Takes out so many lines, for they were said, and does nothing else. */
  sent(said: number, last: (left: Left) => void): Session<Left> {
    return this.hold("exclusive", (held) => {
      const now = this.now(held);
      held.lines = held.lines.slice(said);
      const left = this.left(held, now, 0, undefined);
      return { write: true, value: left, last: () => last(left) };
    });
  }

  /**
   * A call that only reads: undefined when something is due, ready or not sent, which goes first; or when it has said a
   * line that is not its answer, for that is kept by the write of a turn. Whoever `stays` sends in its own time what is not
   * sent, and answers meanwhile.
   */
  look(call: Call<W>, stays = false): Session<Left | undefined> {
    return this.hold("shared", (held) => {
      const now = this.now(held);
      const nothing = { write: false, value: undefined };
      const { lines } = held;
      if (held.live?.busy(now) || (lines.length > 0 && !stays)) return nothing;
      if (held.live !== undefined && this.calls.isIdle(held.live.calls)) return nothing;
      held.live?.reach(now);
      attempt(held, call, () => {});
      if (held.lines.length > lines.length) {
        held.lines = lines;
        return nothing;
      }
      return { write: false, value: this.left(held, now, 0, undefined) };
    });
  }

  /** Whether another process wrote the store since the last turn. */
  changed(): boolean {
    return this.app.path !== undefined && this.mark !== markOf(this.app.path);
  }

  /** The time of a turn: the clock's, and never less than the world has seen. */
  private now({ live, begins }: Held<W, V>): bigint {
    const now = this.app.clock();
    if (live === undefined) return now;
    if (begins) live.start(now);
    const seen = live.now();
    return seen > now ? seen : now;
  }

  private perform(held: Held<W, V>, now: bigint, calls: readonly Call<W>[]): Left {
    const { live } = held;
    let room = MOST;
    let fell = 0;
    const since = live?.next();
    const step = (): boolean => {
      const did = room > 0 ? live?.advance(now) : undefined;
      if (did === undefined) return false;
      room -= 1;
      if (did === "fell") fell += 1;
      return true;
    };
    while (step());
    if (room > 0 && live !== undefined) {
      live.reach(now);
      this.calls.arrive(live);
      while (step());
    }
    held.keepLines();
    for (const call of calls) {
      if (room <= 0) break;
      room -= 1;
      attempt(held, call, () => {
        while (step());
        held.keepLines();
      });
    }
    if (live !== undefined) this.calls.take(live);
    return this.left(held, now, fell, since);
  }

  private left({ live, lines }: Held<W, V>, now: bigint, fell: number, since: bigint | undefined): Left {
    return { more: live?.busy(now) ?? false, next: live?.next(), lines, fell, since };
  }

  // ---- the store ----

  /** Runs `body` on the world with the lock held from before the read until after the write. */
  private hold<T>(
    mode: LockMode,
    body: (held: Held<W, V>) => { readonly write: boolean; readonly value: T; readonly last?: () => void },
  ): Session<T> {
    const { path } = this.app;
    if (path === undefined) {
      this.known ??= { held: new Held(this.app), bytes: undefined, at: 0n, beside: undefined };
      const { held } = this.known;
      const { value } = body(held);
      held.begins = false;
      return { ok: true, value };
    }
    // The file is replaced whole, so whoever only reads needs nobody to wait while it is the same.
    if (mode === "shared" && this.known !== undefined && !this.changed()) {
      return { ok: true, value: this.kept(this.known, body).value };
    }
    const locked = lock(path, mode, this.patience);
    if (!locked.ok) return locked;
    // Of a turn that is not written nothing has been, and what it took and heard is there for the next.
    const undo = this.calls.undo();
    let isDone = false;
    try {
      if (this.changed()) this.known = undefined;
      const known = this.known ?? this.read(path);
      if ("ok" in known) return known;
      const before = known.held.w.save();
      const { write, value, last } = this.kept(known, body);
      if (write) {
        const saved = this.write(path, known, before);
        if (!saved.ok) return saved;
        last?.();
      }
      isDone = true;
      return { ok: true, value };
    } catch (e) {
      if (e instanceof Unavailable) return { ok: false, error: e.error };
      throw e;
    } finally {
      if (!isDone) undo();
      locked.release();
    }
  }

  /** What `body` gives; the world is known after it only when it came to its end. */
  private kept<T>(known: Known<W, V>, body: (held: Held<W, V>) => T): T {
    this.known = undefined;
    const value = body(known.held);
    // A world that has not begun in the store begins anew.
    if (!known.held.begins) this.known = known;
    return value;
  }

  private read(path: string): Known<W, V> | { readonly ok: false; readonly error: StoreError } {
    const { app } = this;
    const held = new Held(app);
    const form = formOf(app.program, app.manifest, app.waits, held);
    const loaded = load(app.program, form, held.w, path);
    if (!loaded.ok) return loaded;
    this.mark = markOf(path);
    return {
      held,
      bytes: loaded.value,
      at: timeOf(held),
      beside: held.begins ? undefined : beside(form, held.w, held.live),
    };
  }

  /**
   * Writes the world when more than the time is another than in the store, or the store is far behind. Else it is as
   * `before` again: what is in no store is not kept, for another process would not know of it.
   */
  private write(path: string, { held, bytes, at, beside: stored }: Known<W, V>, before: unknown): Session<undefined> {
    const { app } = this;
    const form = formOf(app.program, app.manifest, app.waits, held);
    const now = beside(form, held.w, held.live);
    if (stored !== undefined && stored === now && timeOf(held) - at < BEHIND) {
      held.w.restore(before);
      return { ok: true, value: undefined };
    }
    this.known = undefined;
    const saved = save(form, held.w, path, bytes);
    if (!saved.ok) return saved;
    held.begins = false;
    this.mark = markOf(path);
    this.known = { held, bytes: saved.value, at: timeOf(held), beside: now };
    return { ok: true, value: undefined };
  }
}

function timeOf<W extends rt.Machine, V>({ live }: Held<W, V>): bigint {
  return live?.now() ?? 0n;
}

/** Makes the call, then what it makes ready. One that is told of a stop is undone by it, and nothing else is. */
function attempt<W extends rt.Machine, V>(held: Held<W, V>, call: Call<W>, goOn: () => void): void {
  const { w, live, lines, out } = held;
  const make = () => {
    call.make(w, live);
    if (call.said === undefined) held.keepLines();
    else call.said(out.take());
    goOn();
  };
  if (call.stopped === undefined) {
    make();
    return;
  }
  const [saved, calls] = [w.save(), live?.calls ?? []];
  try {
    make();
  } catch (e) {
    w.restore(saved);
    if (live !== undefined) live.calls = calls;
    held.lines = lines;
    call.stopped(stopOf(e));
  }
}

/** The code of what ended the evaluation of a program. */
export function stopOf(e: unknown): string {
  if (e instanceof rt.Stop || e instanceof rt.Blocked) return e.code;
  // A `RangeError` is JavaScript's own stack: a recursion that does not end.
  if (!(e instanceof RangeError)) toLog(`error: ${bugOf(e)}\n`);
  return "E-RUNTIME";
}

/** Which file it is, and when it was written: a replaced store is another one. */
function markOf(path: string): string {
  try {
    const { ino, mtimeNs, size } = statSync(path, { bigint: true });
    return `${ino} ${mtimeNs} ${size}`;
  } catch (e) {
    if (isSystemError(e) && e.code === "ENOENT") return "";
    throw e;
  }
}
