// A history on a printed program, as plain data a terminal or a page can draw. Every world, every word a server says and
// every law comes from the program (gen/bun, or one with a mistake planted); nothing here knows what Raft is.
import type * as cluster from "../../gen/bun/src/raft/cluster.ts";
import type * as laws from "../../gen/bun/src/raft/laws.ts";
import type * as wire from "../../gen/bun/src/raft/wire.ts";
import { read, type Value } from "./values.ts";

/** The modules of a printed program that a history needs. */
export type Program = { cluster: typeof cluster; laws: typeof laws; wire: typeof wire };
type Move = cluster.Move;
type World = ReturnType<Program["cluster"]["after"]>;

export type ServerView = {
  no: number;
  role: string;
  term: number;
  vote: number | null;
  /** How many entries of the log are known to be committed. */
  committed: number;
  log: { term: number; text: string }[];
};
/** A message under way, and what it says in words. */
export type MessageView = { from: number; to: number; term: number; says: string };
export type WorldView = { servers: ServerView[]; net: MessageView[] };

/** The laws of figure 3 by the name they have in laws.slg, each asked of the world before a move and the one after it. */
const LAWS: Record<string, (p: Program, was: World, now: World) => boolean> = {
  election_safety: (p, _, now) => p.laws.oneLeaderATerm(now),
  leader_append_only: (p, was, now) => p.laws.leadersOnlyAppend(was, now),
  log_matching: (p, _, now) => p.laws.logsMatch(now),
  leader_completeness: (p, _, now) => p.laws.leadersAreComplete(now),
  state_machine_safety: (p, _, now) => p.laws.machinesAgree(now),
};

/** The laws a move broke. */
function broken(p: Program, was: World, now: World): string[] {
  return Object.keys(LAWS).filter((name) => !LAWS[name]?.(p, was, now));
}

/** One move of a history: the world it leaves, and the laws it broke. */
export type Frame = {
  what: string;
  world: WorldView;
  /** The place under way of the message this move took, in the world before it. */
  took: number | null;
  broken: string[];
};

/** A history from START to its end or to the first law it breaks, without the moves that change nothing to be seen. */
export function frames(p: Program, history: string): Frame[] {
  let was = p.cluster.start();
  const all: Frame[] = [
    { what: "Three servers have founded a cluster, two more could join it", world: look(p, was), took: null, broken: [] },
  ];
  for (const m of moves(p, history)) {
    const now = p.cluster.after(was, m);
    const frame = { what: told(p, was, m), world: look(p, now), took: took(was, m), broken: broken(p, was, now) };
    if (frame.broken.length > 0 || !Bun.deepEquals(frame.world, all.at(-1)?.world)) all.push(frame);
    if (frame.broken.length > 0) break;
    was = now;
  }
  return all;
}

function took(was: World, m: Move): number | null {
  return (m.kind === "Deliver" || m.kind === "Lose") && was.net.length > 0 ? Number(m.n % BigInt(was.net.length)) : null;
}

/** The moves of a history: each line one step as the toolchain prints it, `TimeOut(1), arrivals: [0, 3]`. */
function moves(p: Program, history: string): Move[] {
  const lines = history.split("\n").filter((l) => l.trim() !== "" && !l.startsWith("#"));
  return lines.flatMap((line) => {
    const step = read(`happens(${line})`);
    if (typeof step !== "object" || Array.isArray(step)) throw new Error(`no step: ${line}`);
    const [what, arrivals = []] = step.args;
    if (!Array.isArray(arrivals)) throw new Error(`no arrivals: ${line}`);
    return [move(p, what), ...arrivals.map((n) => p.cluster.Move.make("Deliver", [n, false]))];
  });
}

function move(p: Program, what: Value | undefined): Move {
  if (typeof what !== "object" || Array.isArray(what)) throw new Error("a step begins with a move");
  return p.cluster.Move.make(what.name, what.args);
}

/** A move as a person reads it. */
function told(p: Program, was: World, m: Move): string {
  if (m.kind === "TimeOut") return `S${m.no} hears from no leader and stands for election`;
  if (m.kind === "Ask") return `A client asks a leader for ${m.value}`;
  if (m.kind === "Change") return `A leader is asked to let S${m.who} join, or leave when it is a member`;
  if (m.kind === "Beat") return "A leader tells the others what they lack";
  if (m.kind === "Restart") return `S${m.no} stops and starts again with what it stored`;
  const message = was.net[took(was, m) ?? -1];
  if (!message) return "Nothing is under way";
  const { from, to, term, says } = view(p, message);
  const what = `S${from} to S${to}, term ${term}: ${says}`;
  return m.kind === "Lose" ? `Lost: ${what}` : `Arrives${m.keep ? ", and will come again" : ""}: ${what}`;
}

function view(p: Program, m: World["net"][number]): MessageView {
  const [from, to, term, ...words] = p.wire.written(m).split(" ");
  return { from: Number(from), to: Number(to), term: Number(term), says: spoken(words) };
}

/** What an entry holds, without its term: a value, or the servers of the cluster. */
function held(entry: string): string {
  return entry.includes("=") ? `{${entry.split("=")[1]}}` : entry.replace(/^\d+:/, "");
}

/** The words of a message on the wire (wire.slg) as a sentence. */
function spoken([kind, ...rest]: string[]): string {
  const [first, second, commit, ...entries] = rest;
  if (kind === "ask") return `vote for me, my log ends with entry ${second} of term ${first}`;
  if (kind === "yes") return "you have my vote";
  if (kind === "no") return "no vote from me";
  if (kind === "lacks") return "I lack the entry before those";
  if (kind === "upto") return `I hold your log up to entry ${first}`;
  if (kind === "append") {
    const what = entries.length ? entries.map((e) => `${held(e)} (term ${Number.parseInt(e, 10)})`).join(", ") : "nothing";
    return `append ${what} after entry ${second} of term ${first}; committed up to ${commit}`;
  }
  throw new Error(`no message begins with ${kind}`);
}

function look(p: Program, w: World): WorldView {
  const servers = [...w.servers].map(([no, s]) => ({
    no: Number(no),
    role: s.role.kind,
    term: Number(s.kept.term),
    vote: s.kept.vote.kind === "Some" ? Number(s.kept.vote.value) : null,
    committed: Number(s.commit) + 1,
    log: s.kept.log.map((e) => ({ term: Number(e.term), text: held(p.wire.entry(e)) })),
  }));
  return { servers, net: w.net.map((m) => view(p, m)) };
}
