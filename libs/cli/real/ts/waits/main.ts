// The `cli` library's runtime for TypeScript (libs/cli/real/ts): an app in which something waits. A command does what
// is due, its rule and what is ready, and ends; `serve` stays and does what falls due.

import type * as rt from "../../../runtime/index.ts";
import { commands, helpText, parse } from "../args.ts";
import { binOf, EXIT, failure, type Output, stopped, storeFailure, storePath, variable, writeAll } from "../shell.ts";
import { isSystemError } from "../store/system-error.ts";
import { MS, pretended, system } from "./clock.ts";
import { Sender } from "./sender.ts";
import { type App, type Call, type Left, Turns } from "./turn.ts";

const SERVE = "serve";
const SECOND = 1_000_000_000n;

const DONE: Output = { stdout: "", stderr: "", code: EXIT.ok };

/** The process: argv and the environment in, standard output and error and an exit code out. */
export function main(waits: rt.Waits<rt.Machine>): NonNullable<rt.Library["main"]> {
  return <W extends rt.Machine, V>(
    manifest: rt.App<W>,
    program: rt.Program<W, V>,
    libraries: readonly rt.Library[],
  ): void => {
    const path = storePath(manifest, process.env);
    const file = variable(manifest, process.env, "CLOCK");
    const clock = file === undefined ? system : pretended(file);
    const app = { program, manifest, libraries, waits: waits as unknown as rt.Waits<W>, path, clock };
    void run(app, process.argv.slice(2))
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

async function run<W extends rt.Machine, V>(app: App<W, V>, argv: readonly string[]): Promise<Output> {
  const cmds = commands(app.manifest);
  const { falls } = app.waits;
  const help = helpText(binOf(app.manifest), cmds, falls ? [SERVE] : []);
  const parsed = parse(cmds, argv);
  if (parsed.kind === "help") {
    return parsed.stream === "stdout"
      ? { stdout: help, stderr: "", code: EXIT.ok }
      : { stdout: "", stderr: help, code: EXIT.usage };
  }
  if (falls && argv[0] === SERVE) {
    return argv[1] === undefined ? serve(app) : failure(`unexpected argument "${argv[1]}"`, EXIT.usage);
  }
  if (parsed.kind === "usage") return failure(parsed.message, EXIT.usage);
  return command(app, { rule: parsed.command.rule, values: parsed.values, answer: "" });
}

/** Turns until the call has its answer and nothing is ready. */
function command<W extends rt.Machine, V>(app: App<W, V>, call: Call<W>): Output {
  const turns = new Turns(app);
  if (call.rule.reads) {
    const looked = turns.look(call);
    if (!looked.ok) return storeFailure(looked.error, app.path ?? "");
    if (looked.value !== undefined) return replied(call);
  }
  const sender = new Sender(app.path, turns);
  const late = new Late();
  let answered = false;
  for (let more = true; more || call.reply === undefined; ) {
    const left = sender.turn(call);
    if (!left.ok) return storeFailure(left.error, app.path ?? "");
    more = left.value.more;
    late.say(left.value);
    if (call.reply !== undefined && !answered) {
      answered = true;
      writeAll(1, call.answer);
    }
    const sent = sender.send(left.value.lines);
    if (!sent.ok) return storeFailure(sent.error, app.path ?? "");
  }
  return { ...replied(call), stdout: "" };
}

function replied<W>(call: Call<W>): Output {
  if (call.reply?.kind === "Err") return failure(call.reply.error.name, EXIT.refused);
  return { ...DONE, stdout: call.answer };
}

/** Turns whenever something is due or another process wrote, until a signal ends it between two of them. */
async function serve<W extends rt.Machine, V>(app: App<W, V>): Promise<Output> {
  const stop = Promise.withResolvers<void>();
  let stopped = false;
  for (const signal of ["SIGINT", "SIGTERM"] as const) {
    process.on(signal, () => {
      stopped = true;
      stop.resolve();
    });
  }
  const turns = new Turns(app);
  const sender = new Sender(app.path, turns);
  const alone = sender.stay();
  if (!alone.ok) return storeFailure(alone.error, app.path ?? "");
  const pause = (ns: bigint) => Promise.race([Bun.sleep(Number((ns + MS - 1n) / MS)), stop.promise]);
  const late = new Late();
  while (!stopped) {
    const left = sender.turn(undefined);
    if (!left.ok && left.error === "contended") continue;
    if (!left.ok) return storeFailure(left.error, app.path ?? "");
    late.say(left.value);
    const sent = sender.send(left.value.lines);
    if (!sent.ok) return storeFailure(sent.error, app.path ?? "");
    const { more, next } = left.value;
    // A signal is heard between two turns.
    await pause(0n);
    for (let now = app.clock(); !more && !stopped && !turns.changed(); now = app.clock()) {
      const wait = next === undefined || next - now > SECOND ? SECOND : next - now;
      if (wait <= 0n) break;
      await pause(wait);
    }
  }
  return DONE;
}

/** Says on standard error that what was due did not fit into one turn, and when all of it was done. */
class Late {
  private fell = 0;
  private behind = false;

  say({ more, fell, since }: Left): void {
    this.fell += fell;
    if (more && !this.behind && since !== undefined && fell > 0) {
      this.behind = true;
      writeAll(2, `catching up: due since ${new Date(Number(since / MS)).toISOString()}\n`);
    }
    if (more) return;
    if (this.behind) writeAll(2, `caught up: ${this.fell} done\n`);
    this.fell = 0;
    this.behind = false;
  }
}
