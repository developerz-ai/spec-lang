// The `cli` library's runtime for TypeScript (libs/cli/real/ts): a program its user runs from a shell.
// From the manifest: `@bin(name)` names it, `@store(file(path))` keeps its world (`<BIN>_STORE` moves it), and
// each rule with `@on(cli("name"))` is a command.

import * as rt from "../../runtime/index.ts";
import { commands, helpText, parse } from "./args.ts";
import { CallLog, Unwritable, unlogged } from "./log.ts";
import { Out } from "./out.ts";
import {
  type Environment,
  EXIT,
  failure,
  type Output,
  refused,
  stopped,
  storeFailure,
  storePath,
  writeAll,
} from "./shell.ts";
import { layout, worldForm } from "./store/codec.ts";
import { withStore } from "./store/session.ts";

/** One whole run, as bytes and an exit code. */
export function run<W extends rt.Machine, V>(
  app: rt.App<W>,
  program: rt.Program<W, V>,
  libraries: readonly rt.Library[],
  argv: readonly string[],
  env: Environment,
): Output {
  const cmds = commands(app);
  const help = helpText(app.executable, cmds);
  const parsed = parse(cmds, argv);
  if (parsed.kind === "help") {
    return parsed.stream === "stdout"
      ? { stdout: help, stderr: "", code: EXIT.ok }
      : { stdout: "", stderr: help, code: EXIT.usage };
  }
  if (parsed.kind === "usage") return failure(parsed.message, EXIT.usage);

  const out = new Out();
  const w = program.world({ ...rt.realHandlers(program, libraries), out });
  const rule = parsed.command.rule;
  const path = storePath(app, env);
  const invoke = (): { readonly commit: boolean; readonly value: rt.Reply } => {
    const reply = rt.reply(rule, w, parsed.values);
    return { commit: reply.kind === "Ok" && !rule.reads, value: reply };
  };
  let reply: rt.Reply;
  let said = "";
  if (path === undefined) {
    said = unlogged(app, env);
    reply = invoke().value;
  } else {
    const log = CallLog.of(app, env);
    if (log instanceof Unwritable) return failure(log.message, EXIT.store);
    const form = worldForm(layout(program, app));
    const session = withStore(
      program,
      form,
      w,
      path,
      rule.reads ? "shared" : "exclusive",
      invoke,
      (reply, read, wrote) => {
        const initial = () => form.encode(program.world({ ...rt.realHandlers(program, libraries), out }));
        const wrong = log?.add(app, { rule, args: parsed.values, reply, read, wrote, initial });
        if (wrong !== undefined) said = `${wrong.message}\n`;
      },
    );
    if (!session.ok) return storeFailure(session.error, path);
    reply = session.value;
  }
  if (reply.kind === "Err") {
    const told = refused(app, reply.error);
    return { ...told, stderr: said + told.stderr };
  }
  // Lines are printed only now, after the commit.
  return { stdout: out.take(), stderr: said, code: EXIT.ok };
}

/** The process: argv and the environment in, standard output and error and an exit code out. */
export function main<W extends rt.Machine, V>(
  app: rt.App<W>,
  program: rt.Program<W, V>,
  libraries: readonly rt.Library[],
): void {
  let out: Output;
  try {
    out = run(app, program, libraries, process.argv.slice(2), process.env);
  } catch (e) {
    out = stopped(e);
  }
  writeAll(1, out.stdout);
  writeAll(2, out.stderr);
  process.exit(out.code);
}
