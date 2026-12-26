// `kills.txt`: an app that is killed at drawn moments, and that the engine calls the same all the same (README.md: an
// app that is killed). The app is asked from outside only, so any target's can be, and one can go on where another was.
import {
  appendFileSync,
  closeSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  openSync,
  readFileSync,
  realpathSync,
  renameSync,
  rmdirSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { connect } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { takeFile } from "../lib/flock.ts";
import { capture } from "./process.ts";
import { type Runs, variableOf } from "./runs.ts";
import { hasOpen } from "./usage.ts";

/** One call: what a shell gives the app, and the same as a statement of a test. `isRequest`: method, path and body of one. */
export type Spoken = { args: string[]; says: string; isRequest?: boolean };
export type Kills = {
  /** How many calls are drawn. */
  rounds: number;
  /** The first is one at a shell and never refused, and what it makes wait is due within a minute. */
  calls: Spoken[];
  /** Calls that only read, and together show what there is. */
  asks: Spoken[];
  /** The lines of what waits: what a call answers has another form. */
  due?: RegExp;
  /** The variable that names the file in which the outside writes `ask <operation> <key>` for each call that it gets. */
  outside?: string;
  /** How it is called to stay. */
  serve: string[];
  /** How many attempts a run of a task makes: each asks the outside again, under the same keys. One, when it says none. */
  attempts: Map<string, number>;
};

export function parseKills(text: string): Kills {
  const kills: Kills = { rounds: 0, calls: [], asks: [], serve: ["serve"], attempts: new Map() };
  for (const [i, line] of text.split("\n").entries()) {
    if (line === "" || line.startsWith("#")) continue;
    const rounds = /^rounds (\d+)$/.exec(line)?.[1];
    const due = /^due (.+)$/.exec(line)?.[1];
    const outside = /^outside (\w+)$/.exec(line)?.[1];
    const [, task, attempts] = /^attempts ([\w.]+) (\d+)$/.exec(line) ?? [];
    const serve = /^serve (\[(?:"[^"]*",?)*\])$/.exec(line)?.[1];
    const [, word, args = "", says = ""] = /^(call|request|ask) (\[(?:"(?:[^"\\]|\\.)*",?)*\]) (.+)$/.exec(line) ?? [];
    if (rounds !== undefined && kills.rounds === 0) kills.rounds = Number(rounds);
    else if (due !== undefined && kills.due === undefined) kills.due = new RegExp(due);
    else if (outside !== undefined && kills.outside === undefined) kills.outside = outside;
    else if (serve !== undefined && kills.serve.length === 1) kills.serve = JSON.parse(serve) as string[];
    else if (task !== undefined) kills.attempts.set(task, Number(attempts));
    else if (word === "request" && kills.calls.length > 0) kills.calls.push({ args: JSON.parse(args), says, isRequest: true });
    else if (word === "call" || word === "ask") kills[`${word}s`].push({ args: JSON.parse(args), says });
    else
      throw new Error(
        `kills.txt:${i + 1}: ${JSON.stringify(line)} is not \`rounds <n>\`, \`due <pattern>\`, \`outside <variable>\`, \`serve <args>\`, \`attempts <task> <n>\`, \`call <args> <statement>\`, \`request ..\` after one, or \`ask ..\``,
      );
  }
  if (kills.rounds === 0 || kills.calls.length === 0 || kills.asks.length === 0)
    throw new Error("kills.txt: needs `rounds`, a `call` and an `ask`");
  return kills;
}

/** What a statement said, line by line, in the engine's world; `undefined` for one that it did not get to. */
export type World = (statements: string[]) => Promise<(string[] | undefined)[]>;

/** The engine's world after some statements. */
export const engineOf =
  (spec: string, program: string): World =>
  async (statements) => {
    const ran = await capture([spec, "run", program, statements.join("; "), "--json"]);
    type Did = { changed: string[] };
    const did = (JSON.parse(ran.out) as { result?: { did?: Did[] } }).result?.did ?? [];
    const said = (c: string): string[] => (c.startsWith("out.sent: ") ? [JSON.parse(c.slice("out.sent: ".length)) as string] : []);
    return statements.map((_, i) => did[i]?.changed.flatMap(said));
  };

/** Numbers that a seed decides: splitmix32. */
export function drawn(seed: number): (below: number) => number {
  let state = seed >>> 0;
  return (below) => {
    state = (state + 0x9e3779b9) >>> 0;
    let z = state;
    z = Math.imul(z ^ (z >>> 16), 0x21f0aaad);
    z = Math.imul(z ^ (z >>> 15), 0x735a2d97);
    return ((z ^ (z >>> 15)) >>> 0) % below;
  };
}

/** The longest a clock is moved in one round. */
const FAR_MS = 1_500;
/** How far it is moved at the end, and how long `serve` may then take. */
const LAST_MS = 60_000;
const PATIENCE_S = 60;
/** What `strace` begins with here. Who ends it ends the app under it too: one that goes on would hold the judge's pipes for ever. */
export const STRACE = ["strace", "--follow-forks", "--quiet=all", "--kill-on-exit"];
/** What a call ends with that goes on for so long though nobody killed it: the code of `timeout`. */
const LATE = 124;
/** How long an app is asked while calls are out and nothing changes, and how often while its file does. */
const REST = { ms: PATIENCE_S * 1000, looks: 1_000 };

/** When a call is killed: after so many milliseconds, or as soon as one more call to the outside is out. */
type When = number | "asked";

/** What a call came to: the lines that were said while it ran, and its exit code, none when it was killed first. */
export type Told = { code: number | null; said: string[]; err: string; ms: number };

/** The app at a shell of its own: one store, one clock, and one file for what all its processes say. */
export class Shell {
  /** By the name that the system has for it: `strace` says that one. */
  private readonly dir = realpathSync(mkdtempSync(join(tmpdir(), "corpus-kills-")));
  private readonly clock = join(this.dir, ".clock");
  /** The standard output of all its processes. */
  readonly log = join(this.dir, ".lines");
  /** What the outside was asked, between `kill` and `dead` the time of a kill, and after `out` the calls that were out then. */
  private readonly asked = join(this.dir, ".asked");
  readonly store: string;
  /** The lock of whoever sends the lines of what waits. */
  readonly place: string;
  private readonly env: Record<string, string | undefined>;
  private server: ReturnType<typeof Bun.spawn> | undefined;
  /** Where that listens; nothing when it ends first. */
  private address: Promise<string | undefined> = Promise.resolve(undefined);
  /** An app that begins at 0 begins in the world that a test begins in. */
  private now = 0;

  /** The app of each language that takes part; `next` says whose turn it is. */
  constructor(
    private readonly executables: string[],
    app: Pick<Runs, "bin" | "store">,
    private readonly next: () => number,
    private readonly kills: Pick<Kills, "serve" | "outside"> = { serve: ["serve"] },
  ) {
    this.store = join(this.dir, app.store);
    this.place = `${this.store}.out.lock`;
    this.env = { ...process.env, [variableOf(app.bin, "CLOCK")]: this.clock };
    if (kills.outside !== undefined) this.env[kills.outside] = this.asked;
    writeFileSync(this.log, "");
    writeFileSync(this.asked, "");
    this.pass(0);
  }

  pass(ms: number): void {
    this.now += ms;
    this.show(this.now);
  }

  /** Somebody sets the clock back, until time passes again. */
  setBack(ms: number): void {
    this.show(Math.max(0, this.now - ms));
  }

  private show(ms: number): void {
    // Replaced whole: the app may look at any moment.
    writeFileSync(`${this.clock}.new`, String(ms));
    renameSync(`${this.clock}.new`, this.clock);
  }

  /** Every line so far, of all processes, in the order they were written. */
  lines(): string[] {
    return readFileSync(this.log, "utf8").split("\n").slice(0, -1);
  }

  /** The first call to the outside that no kill excuses, and why. */
  askedAgain(attempts: Kills["attempts"]): string | undefined {
    return askedAgain(readFileSync(this.asked, "utf8").split("\n"), attempts);
  }

  /** Begins anew with what the outside was asked, as the store does that the judge puts back. */
  forget(): void {
    writeFileSync(this.asked, "");
  }

  /** What is in the store, nothing while there is none. */
  file(): string {
    return existsSync(this.store) ? readFileSync(this.store, "utf8") : "";
  }

  /** The lines that the store keeps until somebody has sent them. */
  kept(): string[] {
    const text = this.file();
    return text === "" ? [] : ((JSON.parse(text) as { kernel?: { lines?: string[] } }).kernel?.lines ?? []);
  }

  /**
   * The keys of the calls to the outside that are out in the store. Its tasks have no key of their own. None are in a store
   * that a kill left half written: what the app makes of that one is what it is judged by.
   */
  calls(): string[] {
    type Out = { run: [task: string, number: number]; step: number[] };
    const text = this.file();
    let store: { kernel?: { calls?: Out[] } } = {};
    try {
      if (text !== "") store = JSON.parse(text);
    } catch {
      return [];
    }
    return (store.kernel?.calls ?? []).map(({ run: [task, number], step }) => `${task}/#${number}/${step.join(".")}`);
  }

  /** How many calls to the outside have no answer. */
  open(): number {
    const lines = readFileSync(this.asked, "utf8").split("\n");
    const of = (word: string) => lines.filter((line) => line.startsWith(word)).length;
    return of("ask ") - of("end ");
  }

  /** Kills it, and has that in the file of what the outside was asked: others may go on with its calls at once. */
  private kill(child: ReturnType<typeof Bun.spawn>): Promise<void> {
    appendFileSync(this.asked, "kill\n");
    child.kill("SIGKILL");
    return child.exited.then(() => this.died());
  }

  /** One was killed and is gone: whose reply is in the file now is asked no more. */
  died(): void {
    appendFileSync(this.asked, "dead\n");
    appendFileSync(this.asked, `out ${this.calls().join(" ")}\n`);
  }

  /** Does it then; what is given back says that nobody waits for it any more. */
  private at(when: When, what: () => void): () => void {
    if (when !== "asked") {
      const timer = setTimeout(what, when);
      return () => clearTimeout(timer);
    }
    const before = this.open();
    const look = setInterval(() => {
      if (this.open() <= before) return;
      clearInterval(look);
      what();
    }, 1);
    return () => clearInterval(look);
  }

  /** Does it when `over` has not been called by then: `is` says that it was. An app may say the same for ever, and no kill excuses that. */
  private late(patience: number, what: () => void): { is: boolean; over: () => void } {
    const late = { is: false, over: () => clearTimeout(timer) };
    const timer = setTimeout(() => {
      late.is = true;
      what();
    }, patience);
    return late;
  }

  private spawn(args: string[], under: string[] = [], out?: number): ReturnType<typeof Bun.spawn> {
    const fd = out ?? openSync(this.log, "a");
    const executable = this.executables[this.next() % this.executables.length] as string;
    try {
      return Bun.spawn([...under, executable, ...args], { cwd: this.dir, env: this.env, stdin: "ignore", stdout: fd, stderr: "pipe" });
    } finally {
      if (out === undefined) closeSync(fd);
    }
  }

  /** A call, killed at that time when it has not ended by itself. `under` is a command that runs it. */
  async call(args: string[], kill?: When, under: string[] = [], patience = PATIENCE_S * 1000): Promise<Told> {
    const before = this.lines().length;
    const began = performance.now();
    const child = this.spawn(args, under);
    let killed: Promise<void> | undefined;
    const dies = () => {
      killed ??= this.kill(child);
    };
    const over = kill === undefined ? undefined : this.at(kill, dies);
    const late = this.late(patience, dies);
    const [err] = await Promise.all([new Response(child.stderr as ReadableStream).text(), child.exited]);
    over?.();
    late.over();
    await killed;
    const ms = performance.now() - began;
    if (late.is) return { code: LATE, said: [], err: `it goes on for ${patience / 1000} s`, ms };
    // 137 is what a shell says that starts the app, and whose own child was killed.
    const code = child.signalCode === null && child.exitCode !== 137 ? child.exitCode : null;
    return { code, said: this.lines().slice(before), err, ms };
  }

  /** Begins a `serve` in place of the one there was, whose lines go to the file of all, or there. */
  async serve(out?: number): Promise<void> {
    await this.end("SIGKILL");
    this.server = this.spawn(this.kills.serve, [], out);
    this.address = addressIn(this.server.stderr as ReadableStream<Uint8Array>);
  }

  /** A request to `serve`, which is killed at that time when it has not answered by then. */
  async request([method, path, body]: string[], kill?: When): Promise<Told> {
    const began = performance.now();
    const server = this.server;
    let killed: Promise<void> | undefined;
    const dies = () => {
      if (server !== undefined) killed ??= this.kill(server);
    };
    const over = kill === undefined ? undefined : this.at(kill, dies);
    const late = this.late(PATIENCE_S * 1000, dies);
    const told = async (): Promise<Pick<Told, "code" | "err">> => {
      const address = await this.address;
      if (address === undefined) return { code: null, err: "nobody listens" };
      try {
        const answer = await fetch(`${address}${path}`, { method, body, headers: { "Content-Type": "application/json" } });
        return { code: answer.ok ? 0 : 1, err: await answer.text() };
      } catch (gone) {
        return { code: null, err: String(gone) };
      }
    };
    const { code, err } = await told();
    over?.();
    late.over();
    await killed;
    const ms = performance.now() - began;
    if (late.is) return { code: LATE, said: [], err: `no answer in ${PATIENCE_S} s`, ms };
    // Without a kill nothing excuses a server that gives no answer.
    return { code: code === null && killed === undefined ? 1 : code, said: [], err, ms };
  }

  /** Waits until `serve` has its place, the lock that it keeps as long as it lives: from then on it hears a signal. */
  async stands(patience = PATIENCE_S * 1000): Promise<boolean> {
    const until = performance.now() + patience;
    while (performance.now() < until && this.isServed()) {
      const free = takeFile(this.place);
      if (free === undefined) return true;
      free();
      await Bun.sleep(20);
    }
    return false;
  }

  /** Waits until `serve` tries for its place, which somebody else has. */
  async tries(patience = PATIENCE_S * 1000): Promise<boolean> {
    const until = performance.now() + patience;
    while (performance.now() < until && this.server !== undefined && this.isServed()) {
      if (hasOpen(this.server.pid, this.place)) return true;
      await Bun.sleep(20);
    }
    return false;
  }

  /** Whether somebody who comes to `serve` now, and has not been there before, stands in its line: neither refused nor sent away. */
  async letsWait(ms: number): Promise<boolean> {
    const { hostname, port } = new URL((await this.address) ?? "http://127.0.0.1:0");
    const { promise, resolve } = Promise.withResolvers<boolean>();
    const socket = connect({ host: hostname, port: Number(port) }, () => setTimeout(resolve, ms, true));
    socket
      .on("error", () => resolve(false))
      .on("close", () => resolve(false))
      .resume();
    return promise.finally(() => socket.destroy());
  }

  isServed(): boolean {
    return this.server?.exitCode === null && this.server.signalCode === null;
  }

  /** Whether the next write of `serve` finds something in its way that it cannot take away: a folder by the name of its file. */
  hinder(does: boolean): void {
    const inTheWay = `${this.store}.${this.server?.pid}.tmp`;
    if (!does) rmdirSync(inTheWay);
    // It may be writing one just now.
    else while (!made(inTheWay)) Bun.sleepSync(1);
  }

  /** The seconds of a processor that a `serve` took which has ended. */
  took(): number {
    return Number(this.server?.resourceUsage()?.cpuTime.total ?? 0) / 1e6;
  }

  /** Ends `serve`; its exit code, none after a kill, which is also the end of one that goes on when it is asked to end. */
  async end(signal: "SIGKILL" | "SIGTERM", patience = PATIENCE_S * 1000): Promise<number | null> {
    if (signal === "SIGKILL" && this.server !== undefined) await this.kill(this.server);
    this.server?.kill(signal);
    const late = setTimeout(() => this.server?.kill("SIGKILL"), patience);
    await this.server?.exited;
    clearTimeout(late);
    return this.server?.exitCode ?? null;
  }

  async close(): Promise<void> {
    await this.end("SIGKILL");
    rmSync(this.dir, { recursive: true });
  }
}

/** Where an app says that it listens. All that it says is read, or it would wait for a reader some day. */
function addressIn(said: ReadableStream<Uint8Array>): Promise<string | undefined> {
  return new Promise((resolve) => {
    const read = async () => {
      const decoder = new TextDecoder();
      let text = "";
      for await (const some of said) {
        text = (text.length > 4096 ? "" : text) + decoder.decode(some, { stream: true });
        const at = /^listening on (\S+)$/m.exec(text)?.[1];
        if (at !== undefined) resolve(at);
      }
      resolve(undefined);
    };
    void read();
  });
}

/**
 * Of the lines of what the outside was asked the first that should not be there, and why. One attempt makes a call once; after
 * a kill it is made again when it was out in the file, with the same arguments, and not when its reply was in the file.
 */
export function askedAgain(lines: string[], attempts: Kills["attempts"]): string | undefined {
  let since: Map<string, number> | undefined = new Map();
  const first = new Map<string, string>();
  let known: string[] = [];
  const answered = new Set<string>();
  for (const line of lines) {
    const [word, , key = ""] = line.split(" ");
    // Meanwhile nobody can say whether it was the one that dies.
    if (word === "kill") since = undefined;
    else if (word === "dead") {
      since = new Map();
      known = [...first.keys()];
    } else if (word === "out") {
      // The file was read after those that were known: a newer call may not have been in it yet.
      const out = new Set(line.split(" "));
      for (const k of known) if (!out.has(k)) answered.add(k);
    } else if (word === "ask") {
      const most = attempts.get(key.slice(0, key.indexOf("/"))) ?? 1;
      const times = (since?.get(key) ?? 0) + 1;
      if (times > most) return `asked twice, and nobody was killed: ${line}`;
      since?.set(key, times);
      const before = first.get(key);
      // A later attempt asks everything again, and with what there is then.
      if (most === 1 && answered.has(key)) return `asked again, and its reply was in the file: ${line}`;
      if (most === 1 && before !== undefined && before !== line) return `asked again with something else: ${before}, then ${line}`;
      if (before === undefined) first.set(key, line);
    }
  }
  return undefined;
}

export const same = (a: string[], b: string[]): boolean => a.length === b.length && a.every((x, i) => x === b[i]);

/**
 * What waited, as the app said it: every line of `fell` in that order. After a kill the app may begin again with one it
 * has said, at most once for each kill.
 */
export function heard(said: string[], fell: string[], kills: number): string | undefined {
  let [next, again] = [0, 0];
  for (const line of said) {
    if (line === fell[next]) next += 1;
    else {
      const back = fell.lastIndexOf(line, next - 1);
      if (next === 0 || back < 0) return `${JSON.stringify(line)} comes before ${JSON.stringify(fell[next] ?? "the end")}`;
      next = back + 1;
      again += 1;
    }
  }
  if (next < fell.length) return `${JSON.stringify(fell[next])} is not said`;
  return again > kills ? `lines are said again ${again} times after ${kills} kills` : undefined;
}

/** What the engine says of `asks` after some statements, and what of all that was said was waiting before. */
export async function asked(kills: Kills, world: World, after: string[]) {
  const said = await world([...after, ...kills.asks.map((a) => a.says)]);
  const fell = said.flatMap((lines) => (lines ?? []).filter((line) => kills.due?.test(line)));
  return { asks: said.slice(after.length), fell, done: said.slice(0, after.length).every((x) => x !== undefined) };
}

type Asked = Awaited<ReturnType<typeof asked>>;

/** Whether the app answered `asks` as the engine did. What else it said meanwhile is due. */
function answers(kills: Kills, engine: Asked, told: Told[]): boolean {
  const answer = (t: Told) => t.said.filter((line) => !kills.due?.test(line));
  return engine.done && told.every((t, i) => t.code === 0 && same(answer(t), engine.asks[i] ?? []));
}

/**
 * The first of these worlds of the engine that the app is in, else what is wrong. A call to the outside that was out when its
 * maker was killed is made by whoever comes next, and may be over only after they have answered: so the app is wrong when
 * it says the same again, nothing is out and its file stands still, however long that took. Else it is asked again, and one
 * that still waits when nothing has changed for so many milliseconds gives no answer, which is not a wrong one.
 */
export async function worldOf(kills: Kills, shell: Shell, worlds: Asked[], most = REST): Promise<Asked | string> {
  let last = "";
  let changed = performance.now();
  for (let look = 0; look < most.looks; look++) {
    const told: Told[] = [];
    for (const a of kills.asks) {
      const t = await shell.call(a.args);
      if (t.code === LATE) return `${JSON.stringify(a.args)}: ${t.err}`;
      told.push(t);
    }
    const found = worlds.find((world) => answers(kills, world, told));
    if (found !== undefined) return found;
    const failed = told.findIndex((t) => t.code !== 0);
    const says =
      failed < 0
        ? `the app says ${JSON.stringify(told.map((t) => t.said))}`
        : `${JSON.stringify(kills.asks[failed]?.args)} ends with ${told[failed]?.code}: ${told[failed]?.err}`;
    const now = `${says} ${shell.file()}`;
    const out = shell.calls().length;
    if (now !== last) [last, changed] = [now, performance.now()];
    else if (out === 0) return says;
    else if (performance.now() - changed > most.ms) return `no answer within ${most.ms / 1000} s: ${out} calls are out, and ${says}`;
  }
  return `no rest: the file of the app has changed at ${most.looks} looks`;
}

/** Plays drawn calls and kills, each by a drawn one of the apps; what is not as in the engine's world, a line each. */
export async function playKills(
  kills: Kills,
  executables: string[],
  app: Pick<Runs, "bin" | "store">,
  world: World,
  seed = 1,
): Promise<string[]> {
  const draw = drawn(seed);
  const shell = new Shell(executables, app, () => draw(executables.length), kills);
  const statements: string[] = [];
  let [killed, usual] = [0, 0];

  const isDue = (line: string): boolean => kills.due?.test(line) ?? false;
  const engine = (after: string[]) => asked(kills, world, after);
  const wrong = (what: string): string[] => [`kills.txt, seed ${seed}: ${what}`, `after ${statements.join("; ")}`];

  try {
    for (let round = 0; round < kills.rounds; round++) {
      if (round > 0) {
        const ms = draw(FAR_MS);
        shell.pass(ms);
        statements.push(`clock.advance(${ms}ms)`);
        const fate = draw(4);
        // One that has just begun is at work when it is killed.
        if (fate <= 1) {
          await shell.serve();
          await Bun.sleep(draw(usual * 1.5));
        }
        if (fate <= 2) {
          await shell.end("SIGKILL");
          killed += 1;
        }
        // Then another goes on, or nobody does until the next, or the one from before.
        if (fate === 1) await shell.serve();
        if (draw(4) === 0) {
          // Time stands still for whoever comes now, and goes on where it was.
          shell.setBack(draw(FAR_MS * 4));
          const { code, err } = await shell.call((kills.asks[0] as Spoken).args);
          if (code !== 0) return wrong(`with the clock set back ${JSON.stringify(kills.asks[0]?.args)} ends with ${code}: ${err}`);
          shell.pass(0);
        }
      }
      // One call, that may be killed, or two at once.
      const fate = round === 0 ? 0 : draw(5);
      const calls = Array.from({ length: fate === 4 ? 2 : 1 }, () => kills.calls[draw(kills.calls.length)] as Spoken);
      const drawnMs = draw(usual * 1.5);
      const kill = fate === 1 ? drawnMs : fate !== 2 ? undefined : kills.outside === undefined ? drawnMs : "asked";
      if (calls.some((call) => call.isRequest) && !shell.isServed()) await shell.serve();
      const told = await Promise.all(calls.map((call) => (call.isRequest ? shell.request : shell.call).call(shell, call.args, kill)));
      const were: string[] = [];
      for (const [i, { code, err, ms }] of told.entries()) {
        const { args, says } = calls[i] as Spoken;
        const refusal = /^error: (\w+)\n$/.exec(err)?.[1];
        if (code === null) killed += 1;
        else if (code === 1 && refusal !== undefined) were.push(`${says} -> fail ${refusal}`);
        else if (code !== 0) return wrong(`${JSON.stringify(args)} ends with ${code}: ${err}`);
        else were.push(says);
        if (code !== null) usual = usual === 0 ? ms : (usual + ms) / 2;
      }
      // What was killed was done or was not. Of two at once either came first.
      const [first = "", second = ""] = were;
      const orders = were.length === 0 ? [[calls[0]?.says ?? ""], []] : were.length === 2 ? [were, [second, first]] : [were];
      let found = orders[0] as string[];
      if (orders.length > 1) {
        const worlds = await Promise.all(orders.map((order) => engine([...statements, ...order])));
        const is = await worldOf(kills, shell, worlds);
        if (typeof is === "string")
          return wrong(`after ${JSON.stringify(calls.map((c) => c.args))}, ${were.length === 0 ? "killed" : "at once"}: ${is}`);
        found = orders[worlds.indexOf(is)] as string[];
      }
      statements.push(...found);
    }
    // At the end nobody calls: `serve` alone does what falls due, says it, and ends when it is asked to.
    await shell.serve();
    const [first] = kills.calls as [Spoken];
    const told = await shell.call(first.args);
    if (told.code !== 0) return wrong(`${JSON.stringify(first.args)} ends with ${told.code}: ${told.err}`);
    shell.pass(LAST_MS);
    statements.push(first.says, `clock.advance(${LAST_MS}ms)`);
    const { fell } = await engine(statements);
    const waited = () => heard(shell.lines().filter(isDue), fell, killed + 1);
    for (let i = 0; waited() !== undefined && i < PATIENCE_S * 10; i++) await Bun.sleep(100);
    const missing = waited();
    if (missing !== undefined) return wrong(`${missing}, and ${PATIENCE_S} s have passed`);
    // One that still starts ends as any process does.
    if (!(await shell.stands())) return wrong(`\`serve\` does not take its place within ${PATIENCE_S} s`);
    const ended = await shell.end("SIGTERM");
    if (ended !== 0) return wrong(`\`serve\` ends with ${ended} when it is asked to`);
    const is = await worldOf(kills, shell, [await engine(statements)]);
    if (typeof is === "string") return wrong(is);
    const again = shell.askedAgain(kills.attempts);
    return again === undefined ? [] : wrong(`the outside is ${again}`);
  } finally {
    await shell.close();
  }
}

/** Makes a folder, unless something has its name. */
function made(folder: string): boolean {
  try {
    mkdirSync(folder);
    return true;
  } catch (e) {
    if ((e as NodeJS.ErrnoException).code === "EEXIST") return false;
    throw e;
  }
}
