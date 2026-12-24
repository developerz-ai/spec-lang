// `kills.txt`: an app that is killed at drawn moments, and that the engine calls the same all the same (README.md: an
// app that is killed). The app is asked from outside only, so any target's can be, and one can go on where another was.
import { closeSync, mkdtempSync, openSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { takeFile } from "../lib/flock.ts";
import { capture } from "./process.ts";
import { type Runs, variableOf } from "./runs.ts";

/** One call: what a shell gives the app, and the same as a statement of a test. */
export type Spoken = { args: string[]; says: string };
export type Kills = {
  /** How many calls are drawn. */
  rounds: number;
  /** The first is never refused, and what it makes wait is due within a minute. */
  calls: Spoken[];
  /** Calls that only read, and together show what there is. */
  asks: Spoken[];
  /** The lines of what waits: what a call answers has another form. */
  due?: RegExp;
};

export function parseKills(text: string): Kills {
  const kills: Kills = { rounds: 0, calls: [], asks: [] };
  for (const [i, line] of text.split("\n").entries()) {
    if (line === "" || line.startsWith("#")) continue;
    const rounds = /^rounds (\d+)$/.exec(line)?.[1];
    const due = /^due (.+)$/.exec(line)?.[1];
    const [, word, args = "", says = ""] = /^(call|ask) (\[(?:"[^"]*",?)*\]) (.+)$/.exec(line) ?? [];
    if (rounds !== undefined && kills.rounds === 0) kills.rounds = Number(rounds);
    else if (due !== undefined && kills.due === undefined) kills.due = new RegExp(due);
    else if (word !== undefined) kills[word === "call" ? "calls" : "asks"].push({ args: JSON.parse(args) as string[], says });
    else
      throw new Error(
        `kills.txt:${i + 1}: ${JSON.stringify(line)} is not \`rounds <n>\`, \`due <pattern>\`, \`call <args> <statement>\` or \`ask ..\``,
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

/** What a call came to: the lines that were said while it ran, and its exit code, none when it was killed first. */
export type Told = { code: number | null; said: string[]; err: string; ms: number };

/** The app at a shell of its own: one store, one clock, and one file for what all its processes say. */
export class Shell {
  private readonly dir = mkdtempSync(join(tmpdir(), "corpus-kills-"));
  private readonly clock = join(this.dir, ".clock");
  private readonly log = join(this.dir, ".lines");
  readonly store: string;
  private readonly env: Record<string, string | undefined>;
  private server: ReturnType<typeof Bun.spawn> | undefined;
  /** An app that begins at 0 begins in the world that a test begins in. */
  private now = 0;

  /** The app of each language that takes part; `next` says whose turn it is. */
  constructor(
    private readonly executables: string[],
    app: Pick<Runs, "bin" | "store">,
    private readonly next: () => number,
  ) {
    this.store = join(this.dir, app.store);
    this.env = { ...process.env, [variableOf(app.bin, "CLOCK")]: this.clock };
    writeFileSync(this.log, "");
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

  private spawn(args: string[], under: string[] = []): ReturnType<typeof Bun.spawn> {
    const fd = openSync(this.log, "a");
    const executable = this.executables[this.next() % this.executables.length] as string;
    try {
      return Bun.spawn([...under, executable, ...args], { cwd: this.dir, env: this.env, stdin: "ignore", stdout: fd, stderr: "pipe" });
    } finally {
      closeSync(fd);
    }
  }

  /** A call, killed after so many milliseconds when it has not ended by itself. `under` is a command that runs it. */
  async call(args: string[], kill?: number, under: string[] = []): Promise<Told> {
    const before = this.lines().length;
    const began = performance.now();
    const child = this.spawn(args, under);
    const timer = kill === undefined ? undefined : setTimeout(() => child.kill("SIGKILL"), kill);
    const [err] = await Promise.all([new Response(child.stderr as ReadableStream).text(), child.exited]);
    clearTimeout(timer);
    // 137 is what a shell says that starts the app, and whose own child was killed.
    const code = child.signalCode === null && child.exitCode !== 137 ? child.exitCode : null;
    return { code, said: this.lines().slice(before), err, ms: performance.now() - began };
  }

  /** Begins a `serve` in place of the one there was. */
  async serve(): Promise<void> {
    await this.end("SIGKILL");
    this.server = this.spawn(["serve"]);
  }

  /** Waits until `serve` has its place, the lock that it keeps as long as it lives: from then on it hears a signal. */
  async stands(patience = PATIENCE_S * 1000): Promise<boolean> {
    const until = performance.now() + patience;
    while (performance.now() < until && this.server?.exitCode === null && this.server.signalCode === null) {
      const free = takeFile(`${this.store}.out.lock`);
      if (free === undefined) return true;
      free();
      await Bun.sleep(20);
    }
    return false;
  }

  /** Ends `serve`; its exit code, none after a kill. */
  async end(signal: "SIGKILL" | "SIGTERM"): Promise<number | null> {
    this.server?.kill(signal);
    await this.server?.exited;
    return this.server?.exitCode ?? null;
  }

  async close(): Promise<void> {
    await this.end("SIGKILL");
    rmSync(this.dir, { recursive: true });
  }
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

/** Whether the app answered `asks` as the engine did. What else it said meanwhile is due. */
export function answers(kills: Kills, engine: Awaited<ReturnType<typeof asked>>, told: Told[]): boolean {
  const answer = (t: Told) => t.said.filter((line) => !kills.due?.test(line));
  return engine.done && told.every((t, i) => t.code === 0 && same(answer(t), engine.asks[i] ?? []));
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
  const shell = new Shell(executables, app, () => draw(executables.length));
  const statements: string[] = [];
  let [killed, usual] = [0, 0];

  const isDue = (line: string): boolean => kills.due?.test(line) ?? false;
  const engine = (after: string[]) => asked(kills, world, after);
  /** Whether the app answers the same. */
  const agrees = async (after: string[], told: Told[]): Promise<boolean> => answers(kills, await engine(after), told);
  const askAll = async (): Promise<Told[]> => {
    const told: Told[] = [];
    for (const a of kills.asks) told.push(await shell.call(a.args));
    return told;
  };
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
      const kill = fate === 1 || fate === 2 ? draw(usual * 1.5) : undefined;
      const told = await Promise.all(calls.map((call) => shell.call(call.args, kill)));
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
      let found = orders.length === 1 ? orders[0] : undefined;
      const seen = found === undefined ? await askAll() : [];
      for (const order of orders) if (found === undefined && (await agrees([...statements, ...order], seen))) found = order;
      if (found === undefined)
        return wrong(
          `after ${JSON.stringify(calls.map((c) => c.args))}, ${were.length === 0 ? "killed" : "at once"}, the app says ${JSON.stringify(seen.map((a) => a.said))}`,
        );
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
    if (missing !== undefined) return wrong(missing);
    // One that still starts ends as any process does.
    if (!(await shell.stands())) return wrong("`serve` does not take its place");
    const ended = await shell.end("SIGTERM");
    if (ended !== 0) return wrong(`\`serve\` ends with ${ended} when it is asked to`);
    const answers = await askAll();
    return (await agrees(statements, answers)) ? [] : wrong(`the app says ${JSON.stringify(answers.map((a) => a.said))}`);
  } finally {
    await shell.close();
  }
}
