// The `cli` library's runtime for TypeScript (libs/cli/real/ts): the store of an app in which something waits. The app's
// states as in any store, then the kernel's under one key.

import * as rt from "../../../runtime/index.ts";
import {
  decode,
  document,
  encode,
  entriesOf,
  type Form,
  Full,
  inOrder,
  layout,
  members,
  named,
  OtherApp,
  quote,
  setStates,
  unfit,
  worldForm,
} from "../store/codec.ts";
import { stepType, withJournal } from "../store/journal.ts";
import type { Json } from "../store/json-reader.ts";

/** What a store holds for the runtime beside the states. */
export interface Kept {
  /** The calls to the outside that are out. */
  readonly live: { calls: readonly rt.Outgoing[] } | undefined;
  /** What waits has said and nobody has sent yet. */
  lines: readonly string[];
  /** There was no store: the world begins. */
  begins: boolean;
}

export interface KernelForm<W> extends Form<W> {
  /** The document without what moves with the time. */
  readonly beside: (w: W) => string;
}

/** The states of the kernel that move with the time: how late it is, when each timer is due next, and the count. */
const MOVING = ["now", "due_next", "counters"];

/** What a turn can change beside the time; undefined for what the store cannot hold. */
export function beside<W extends rt.Machine>(
  form: KernelForm<W>,
  w: W,
  live: rt.Live<W> | undefined,
): string | undefined {
  const { commits: _, ...counted } = live?.kernel.counters.get(w) ?? { commits: 0n };
  try {
    return `${form.beside(w)} ${Object.values(counted).join(" ")}`;
  } catch (e) {
    if (e instanceof Full) return undefined;
    throw e;
  }
}

export function formOf<W extends rt.Machine, V>(
  program: rt.Program<W, V>,
  manifest: rt.App<W>,
  waits: rt.Waits<W>,
  held: Kept,
): KernelForm<W> {
  const own = layout(program, manifest);
  // Nothing waits in the program: a store as any other.
  if (waits.states.length === 0) {
    const plain = worldForm(own);
    const decode = (json: Json, w: W) => {
      plain.decode(json, w);
      held.begins = false;
    };
    return { encode: plain.encode, beside: plain.encode, decode };
  }
  const states = waits.states.map((s) => ({ ...s, type: withJournal(s.type, waits.journal) }));
  const kernel = inOrder(states.map((state) => ({ key: state.name, state })));
  const resting = kernel.filter((s) => !MOVING.includes(s.key));
  const lines = new rt.ListType(rt.text);
  const hasTasks = waits.tasks.length > 0;
  const calls = waits.asks.length > 0 ? new Calls(waits.asks) : undefined;
  const write = (w: W, states: typeof kernel) => {
    const code = living(waits, w).map((r) => `${quote(r.task)}:[${quote(r.body)},${r.number}]`);
    const kept = [`"lines":${encode(lines, held.lines)}`, ...members(states, w)];
    if (calls !== undefined) kept.unshift(`"calls":[${(held.live?.calls ?? []).map((c) => calls.write(c)).join(",")}]`);
    if (hasTasks) kept.unshift(`"code":{${code.join(",")}}`);
    return document([...members(own, w), `"kernel":{${kept.join(",")}}`]);
  };
  return {
    encode: (w) => write(w, kernel),
    beside: (w) => write(w, resting),
    decode: (json, w) => {
      const entries = new Map(entriesOf(json));
      const kept = entries.get("kernel");
      // The version that wrote it had nothing that waits: that begins now, as in a new store.
      if (kept === undefined) {
        setStates(named(own, entries), w);
        return;
      }
      if (kept.kind !== "object") unfit("`kernel` is not an object");
      const states = new Map(kept.entries);
      // Before any state: the other version may have others.
      const runs = codeOf(states.get("code"));
      const bodies = new Map(waits.tasks.map((t) => [t.task, t.body]));
      for (const { task, body, number } of runs) {
        if (bodies.get(task) === body) continue;
        const why = `run ${number} of "${task}" was begun by another version of this program, which can finish it`;
        throw new OtherApp(why as `run ${string}`);
      }
      if (hasTasks) states.delete("code");
      const said = states.get("lines");
      if (said === undefined) unfit("no lines");
      states.delete("lines");
      const out = calls?.read(states.get("calls"));
      if (calls !== undefined) states.delete("calls");
      entries.delete("kernel");
      const read = [...named(own, entries), ...named(kernel, states)];
      setStates(read, w);
      waits.kernel?.index?.(w);
      const live = living(waits, w);
      if (held.live !== undefined && out !== undefined) held.live.calls = out;
      const bodiesOf = (c: rt.Outgoing) => waits.tasks.find((t) => t.task === c.task)?.living(w) ?? [];
      if (out?.some((c) => !bodiesOf(c).includes(c.number))) unfit("a call of a run that does not live");
      const known = (r: Living) => runs.some((k) => k.task === r.task && k.number === r.number);
      if (runs.length !== live.length || !live.every(known)) unfit("`code` does not have the runs that live");
      held.lines = decode(lines, said) as readonly string[];
      held.begins = false;
    },
  };
}

const runType = new rt.TupleType([rt.text, rt.int]);
const makerType = rt.option(rt.int);

/** `{"run":["parcels.bring",4],"step":[1],"call":"http.call","args":{"url":"/"},"by":null}`. */
class Calls {
  constructor(private readonly asks: readonly rt.Ask[]) {}

  write({ task, number, step, name, args, by }: rt.Outgoing): string {
    const params = this.asks.find((a) => a.name === name)?.params ?? [];
    const given = params.map((p, i) => `${quote(p.name)}:${encode(p.type, args[i])}`);
    const maker = encode(makerType, by === undefined ? rt.none : rt.some(by));
    const [run, place] = [encode(runType, [task, number]), encode(stepType, step)];
    return `{"run":${run},"step":${place},"call":${quote(name)},"args":{${given.join(",")}},"by":${maker}}`;
  }

  read(json: Json | undefined): readonly rt.Outgoing[] {
    return json?.kind === "array" ? json.items.map((call) => this.call(call)) : unfit("no calls");
  }

  private call(json: Json): rt.Outgoing {
    const of = json.kind === "object" && json.entries.size === 5 ? json.entries : unfit("not a call");
    const read = (key: string, type: rt.Type): unknown => decode(type, of.get(key) ?? unfit(`a call without ${key}`));
    const [task, number] = read("run", runType) as readonly [string, bigint];
    const name = read("call", rt.text) as string;
    const params = this.asks.find((a) => a.name === name)?.params ?? unfit("a call that no task makes");
    const given = of.get("args");
    if (given?.kind !== "object" || given.entries.size !== params.length) unfit("other arguments");
    const args = params.map((p) => {
      const value = decode(p.type, given.entries.get(p.name) ?? unfit("other arguments"));
      return p.type.conform(value) === undefined ? value : unfit("an argument outside its type");
    });
    const by = rt.someOr(read("by", makerType) as rt.Option<bigint | undefined>, () => undefined);
    return { task, number, step: read("step", stepType) as readonly bigint[], name, args, by };
  }
}

/** The first run of a task that lives, and the hash of what a pass over it evaluates by itself. */
interface Living {
  readonly task: string;
  readonly body: string;
  readonly number: bigint;
}

/** By task, in the order of the program: only a run that lives needs the body it began with. */
function living<W>({ tasks }: rt.Waits<W>, w: W): readonly Living[] {
  return tasks.flatMap(({ task, body, living }) => {
    const [first] = [...living(w)].sort((a, b) => (a < b ? -1 : 1));
    return first === undefined ? [] : [{ task, body, number: first }];
  });
}

const begun = new rt.TupleType([rt.text, rt.int]);

/** `{"parcels.bring":["9f3c0a71d25be846",3]}`. */
function codeOf(json: Json | undefined): readonly Living[] {
  if (json === undefined) return [];
  if (json.kind !== "object") unfit("`code` is not an object");
  return [...json.entries].map(([task, of]) => {
    const [body, number] = decode(begun, of) as readonly [string, bigint];
    return { task, body, number };
  });
}
