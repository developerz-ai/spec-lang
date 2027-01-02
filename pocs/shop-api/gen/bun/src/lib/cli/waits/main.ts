// The `cli` library's runtime for TypeScript (libs/cli/real/ts): an app in which something waits. A command does what
// is due, its rule and what is ready, and ends when the calls to the outside that it makes are answered; `serve` stays
// and does what falls due. Another library may bring commands of its own, and a `serve` in place of this one.

import type * as rt from "../../../runtime/index.ts";
import { commands, helpText, parse } from "../args.ts";
import { unlogged } from "../log.ts";
import {
  DONE,
  EXIT,
  failure,
  type Output,
  refused,
  stopped,
  storeFailure,
  storePath,
  toLog,
  variable,
  writeAll,
} from "../shell.ts";
import type { Session } from "../store/session.ts";
import { isSystemError } from "../store/system-error.ts";
import { MS, pretended, system } from "./clock.ts";
import { Sender } from "./sender.ts";
import { type App, type Call, Command, type Left, Turns } from "./turn.ts";

const SERVE = "serve";
const USAGE = "serve  stays, and does what falls due at its time; without it the next command does";
const SECOND = 1_000_000_000n;

/** How long it waits for the calls that are out when it was told to end. */
export const LAST_MS = 5000;

/** The pause of whoever stays between two tries of a store that cannot be written: a disk may have room again. */
export const PAUSE_MS = 1000;

/** A command that no rule of the program is. */
export interface Own {
  readonly name: string;
  /** Its line in `--help`: with its arguments, and what it does. */
  readonly usage: string;
  run<W extends rt.Machine, V>(app: App<W, V>, args: readonly string[]): Promise<Output>;
}

export function main(waits: rt.Waits<rt.Machine>): NonNullable<rt.Library["main"]> {
  return mainOf(waits, waits.falls ? [{ name: SERVE, usage: USAGE, run: serve }] : []);
}

/** The process: argv and the environment in, standard output and error and an exit code out. */
export function mainOf(waits: rt.Waits<rt.Machine>, own: readonly Own[]): NonNullable<rt.Library["main"]> {
  return <W extends rt.Machine, V>(
    manifest: rt.App<W>,
    program: rt.Program<W, V>,
    libraries: readonly rt.Library[],
  ): void => {
    const path = storePath(manifest, process.env);
    const file = variable(manifest, process.env, "CLOCK");
    const clock = file === undefined ? system : pretended(file);
    const app = { program, manifest, libraries, waits: waits as unknown as rt.Waits<W>, path, clock };
    void run(app, own, process.argv.slice(2))
      .catch(unheard)
      .then((out) => {
        writeAll(1, out.stdout);
        writeAll(2, out.stderr);
        process.exit(out.code);
      });
  };
}

/** Whoever read standard output is gone, and the lines that were not sent stay in the store; or the program stopped. */
function unheard(e: unknown): Output {
  if (isSystemError(e) && e.code === "EPIPE") return failure("standard output is closed", EXIT.refused);
  return stopped(e);
}

async function run<W extends rt.Machine, V>(
  app: App<W, V>,
  own: readonly Own[],
  argv: readonly string[],
): Promise<Output> {
  const cmds = commands(app.manifest);
  const help = helpText(
    app.manifest.executable,
    cmds,
    own.map((o) => o.usage),
  );
  const parsed = parse(cmds, argv);
  if (parsed.kind === "help") {
    return parsed.stream === "stdout"
      ? { stdout: help, stderr: "", code: EXIT.ok }
      : { stdout: "", stderr: help, code: EXIT.usage };
  }
  const other = own.find((o) => o.name === argv[0]);
  if (other === undefined && parsed.kind === "usage") return failure(parsed.message, EXIT.usage);
  toLog(unlogged(app.manifest, process.env));
  if (other !== undefined || parsed.kind === "usage") return (other as Own).run(app, argv.slice(1));
  return command(app, new Command(parsed.command.rule, parsed.values));
}

/** The turns of a process, and how it waits between them. */
class Desk<W extends rt.Machine, V> {
  private bell = Promise.withResolvers<void>();
  /** Between two turns whoever is told something rings, and it is heard once. */
  readonly ring = (): void => this.bell.resolve();
  readonly turns: Turns<W, V>;
  readonly sender: Sender<W, V>;
  private readonly late = new Late();

  constructor(readonly app: App<W, V>) {
    this.turns = new Turns(app, this.ring);
    this.sender = new Sender(app.path, this.turns);
  }

  turn(calls: readonly Call<W>[]): Session<Left> {
    const left = this.sender.turn(calls);
    if (left.ok) this.late.say(left.value);
    return left;
  }

  /** Whether a turn has something to do: something is due, a reply is there, or a call that nobody makes any more. */
  isDue({ next }: Left): boolean {
    return (next !== undefined && next <= this.app.clock()) || this.turns.calls.isReady();
  }

  /** Waits until something is due, a reply comes, somebody rings, or so many milliseconds. */
  async wait({ next }: Left, most: number = Number.POSITIVE_INFINITY): Promise<void> {
    await Promise.race([Bun.sleep(Math.min(waitOf(this.app.clock(), next), most)), this.bell.promise]);
    this.bell = Promise.withResolvers();
  }
}

/** Turns until the call has its answer, nothing is ready and none of its calls to the outside is out. */
async function command<W extends rt.Machine, V>(app: App<W, V>, call: Command<W>): Promise<Output> {
  const desk = new Desk(app);
  const { calls } = desk.turns;
  if (call.reads) {
    const looked = desk.turns.look(call);
    if (!looked.ok) return storeFailure(looked.error, app.path ?? "");
    if (looked.value !== undefined) return replied(app, call);
  }
  let answered = false;
  for (let more = true; more || calls.isOut(); ) {
    const left = desk.turn(call.reply === undefined ? [call] : []);
    if (!left.ok) return storeFailure(left.error, app.path ?? "");
    more = left.value.more || call.reply === undefined;
    if (call.reply !== undefined && !answered) {
      answered = true;
      writeAll(1, call.answer);
    }
    calls.goOut();
    const sent = desk.sender.send(left.value.lines);
    if (!sent.ok) return storeFailure(sent.error, app.path ?? "");
    while (!more && calls.isOut() && !desk.isDue(left.value)) await desk.wait(left.value);
  }
  return { ...replied(app, call), stdout: "" };
}

function replied<W extends rt.Machine, V>(app: App<W, V>, call: Command<W>): Output {
  if (call.reply?.kind === "Err") return refused(app.manifest, call.reply.error);
  return { ...DONE, stdout: call.answer };
}

/** Turns whenever something is due, a reply came or another process wrote, until a signal ends it between two of them. */
async function serve<W extends rt.Machine, V>(app: App<W, V>, args: readonly string[]): Promise<Output> {
  if (args[0] !== undefined) return failure(`unexpected argument "${args[0]}"`, EXIT.usage);
  const desk = new Desk(app);
  const { calls } = desk.turns;
  /** Told to end, it waits so long for the calls that are out. */
  let end: number | undefined;
  for (const signal of ["SIGINT", "SIGTERM"] as const) {
    process.on(signal, () => {
      end ??= performance.now() + LAST_MS;
      calls.close();
      desk.ring();
    });
  }
  const alone = await desk.sender.stay(() => end !== undefined);
  if (!alone.ok) return storeFailure(alone.error, app.path ?? "");
  const isOver = () => end !== undefined && (!calls.isOut() || performance.now() >= end);
  while (!isOver()) {
    const left = desk.turn([]);
    // A signal is heard between two turns.
    await Bun.sleep(0);
    if (!left.ok && left.error === "contended") continue;
    if (!left.ok && left.error === "unwritable") {
      await Bun.sleep(PAUSE_MS);
      continue;
    }
    if (!left.ok) return storeFailure(left.error, app.path ?? "");
    calls.goOut();
    const sent = desk.sender.send(left.value.lines);
    if (!sent.ok) return storeFailure(sent.error, app.path ?? "");
    if (sent.value.length > 0) {
      await Bun.sleep(PAUSE_MS);
      continue;
    }
    while (!left.value.more && !isOver() && !desk.turns.changed() && !desk.isDue(left.value)) {
      await desk.wait(left.value, end === undefined ? undefined : Math.max(0, end - performance.now()));
    }
  }
  desk.sender.finish();
  return DONE;
}

/** How many milliseconds until the next thing is due, one second at most: then the clock and the file are looked at. */
export function waitOf(now: bigint, next: bigint | undefined): number {
  const wait = next === undefined || next - now > SECOND ? SECOND : next - now;
  return wait <= 0n ? 0 : Number((wait + MS - 1n) / MS);
}

/** Says on standard error that what was due did not fit into one turn, and when all of it was done. */
export class Late {
  private fell = 0;
  private behind = false;

  say({ more, fell, since }: Left): void {
    this.fell += fell;
    if (more && !this.behind && since !== undefined && fell > 0) {
      this.behind = true;
      toLog(`catching up: due since ${new Date(Number(since / MS)).toISOString()}\n`);
    }
    if (more) return;
    if (this.behind) toLog(`caught up: ${this.fell} done\n`);
    this.fell = 0;
    this.behind = false;
  }
}
