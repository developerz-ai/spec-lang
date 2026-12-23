// The `cli` library's runtime for TypeScript (libs/cli/real/ts): a turn of an app in which something waits. One hold of
// the store's lock, some commits, one write; killed before the write, nothing of it happened.

import { statSync } from "node:fs";
import * as rt from "../../../runtime/index.ts";
import { Out } from "../out.ts";
import {
  document,
  encode,
  entriesOf,
  type Form,
  Full,
  inOrder,
  layout,
  members,
  OtherStates,
  setStates,
  unfit,
} from "../store/codec.ts";
import type { Json } from "../store/json-reader.ts";
import { LOCK_WAIT_MS, type LockMode, lock } from "../store/lock.ts";
import { load, type Session, save } from "../store/session.ts";
import { isSystemError } from "../store/system-error.ts";
import { type Clock, MS } from "./clock.ts";

/** How much one turn does: whoever waits for the lock has it soon. */
const MOST = 10_000;

/** How long the store may be behind when nothing but the time changed: that will be done again, the same. */
const BEHIND = 60_000n * MS;

/** A call that the user makes: its reply when a turn got to it, and its lines, which are the answer to it. */
export interface Call<W> {
  readonly rule: rt.RuleInfo<W>;
  readonly values: readonly unknown[];
  reply?: rt.Reply;
  answer: string;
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
class Held<W extends rt.Machine, V> {
  readonly out = new Out();
  readonly w: W;
  readonly live: rt.Live<W> | undefined;
  lines: readonly string[] = [];
  /** No turn was before: the world begins. */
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

export class Turns<W extends rt.Machine, V> {
  /** The world of an app without a store. */
  private readonly own: Held<W, V> | undefined;
  /** What the file was when the last turn let go of it. */
  private mark = "";

  constructor(private readonly app: App<W, V>) {
    this.own = app.path === undefined ? new Held(app) : undefined;
  }

  /**
   * Does what is due, then `call`, then what is ready. With `sent`, takes out so many lines first, and does nothing
   * else. `last` runs before the lock is let go, and is told what is left.
   */
  take(call: Call<W> | undefined, sent: number, last: (left: Left) => void): Session<Left> {
    return this.hold("exclusive", (held) => {
      const now = this.now(held);
      held.lines = held.lines.slice(sent);
      const left = sent > 0 ? this.left(held, now, 0, undefined) : this.perform(held, now, call);
      return { write: true, value: left, last: () => last(left) };
    });
  }

  /** A call of a rule that only reads: undefined when something is due, ready or not sent, which goes first. */
  look(call: Call<W>): Session<Left | undefined> {
    return this.hold("shared", (held) => {
      const now = this.now(held);
      const nothing = { write: false, value: undefined };
      if (held.live?.busy(now) || held.lines.length > 0) return nothing;
      held.live?.reach(now);
      this.answer(held, call);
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

  private perform(held: Held<W, V>, now: bigint, call: Call<W> | undefined): Left {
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
    if (room > 0) {
      live?.reach(now);
      if (call !== undefined && call.reply === undefined) {
        held.keepLines();
        this.answer(held, call);
        room -= 1;
        while (step());
      }
    }
    held.keepLines();
    return this.left(held, now, fell, since);
  }

  private answer({ live, w, out }: Held<W, V>, call: Call<W>): void {
    const { rule, values } = call;
    call.reply = live === undefined ? rt.reply(rule, w, values) : rt.replied(rule, live.call(rule, values));
    call.answer = out.take();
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
    const { app } = this;
    if (this.own !== undefined || app.path === undefined) {
      const held = this.own ?? new Held(app);
      const { value } = body(held);
      held.begins = false;
      return { ok: true, value };
    }
    const locked = lock(app.path, mode, LOCK_WAIT_MS);
    if (!locked.ok) return locked;
    try {
      const held = new Held(app);
      const form = formOf(app, held);
      const loaded = load(app.program, form, held.w, app.path);
      if (!loaded.ok) return loaded;
      const at = held.live?.now() ?? 0n;
      const before = held.begins ? undefined : beside(form, held);
      const { write, value, last } = body(held);
      const late = (held.live?.now() ?? 0n) - at >= BEHIND;
      if (write && (late || before === undefined || before !== beside(form, held))) {
        const saved = save(form, held.w, app.path, loaded.value);
        if (!saved.ok) return saved;
      }
      this.mark = markOf(app.path);
      if (write) last?.();
      return { ok: true, value };
    } finally {
      locked.release();
    }
  }
}

interface KernelForm<W> extends Form<W> {
  /** The document without what says how late it is. */
  readonly beside: (w: W) => string;
}

/** The states of the kernel that move with the time: how late it is, when each timer is due next, and the count. */
const MOVING = ["now", "due_next", "counters"];

/** What a turn can change beside the time; undefined for what the store cannot hold. */
function beside<W extends rt.Machine, V>(form: KernelForm<W>, { w, live }: Held<W, V>): string | undefined {
  const { commits: _, ...counted } = live?.kernel.counters.get(w) ?? { commits: 0n };
  try {
    return `${form.beside(w)} ${Object.values(counted).join(" ")}`;
  } catch (e) {
    if (e instanceof Full) return undefined;
    throw e;
  }
}

/** The app's states as in any store, then the kernel's under one key, with the lines that nobody has sent. */
function formOf<W extends rt.Machine, V>(app: App<W, V>, held: Held<W, V>): KernelForm<W> {
  const own = layout(app.program, app.manifest);
  const kernel = inOrder(app.waits.states.map((state) => ({ key: state.name, state })));
  const resting = kernel.filter((s) => !MOVING.includes(s.key));
  const lines = new rt.ListType(rt.text);
  const write = (w: W, states: typeof kernel) => {
    const kept = [`"lines":${encode(lines, held.lines)}`, ...members(states, w)];
    return document([...members(own, w), `"kernel":{${kept.join(",")}}`]);
  };
  return {
    encode: (w) => write(w, kernel),
    beside: (w) => write(w, resting),
    decode: (json, w) => {
      const entries = new Map(entriesOf(json));
      const kept = entries.get("kernel");
      if (kept === undefined) throw new OtherStates('no state "kernel"');
      entries.delete("kernel");
      setStates(own, entries, w);
      held.lines = kernelOf(kept, (states) => setStates(kernel, states, w));
      held.begins = false;
    },
  };
}

/** The kept lines; the other members are for `set`. */
function kernelOf(json: Json, set: (states: ReadonlyMap<string, Json>) => void): readonly string[] {
  if (json.kind !== "object") unfit("`kernel` is not an object");
  const states = new Map(json.entries);
  const lines = states.get("lines");
  if (lines?.kind !== "array") unfit("no lines");
  states.delete("lines");
  set(states);
  return lines.items.map((l) => (l.kind === "string" ? l.value : unfit("not a line")));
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
