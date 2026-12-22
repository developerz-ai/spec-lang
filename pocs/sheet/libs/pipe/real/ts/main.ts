// The `pipe` library's runtime for TypeScript (libs/pipe/real/ts): the app's one rule with `@on(piped)` gets standard
// input and the words after the program's name; what it wrote goes to standard output when it has ended well.
// Exit codes: 0 done, 1 refused, 2 the input is no UTF-8.

import { readFileSync, writeSync } from "node:fs";
import * as rt from "../../runtime/index.ts";
import { Out } from "./out.ts";

interface Output {
  readonly text: string;
  readonly error: string;
  readonly code: number;
}

function refused(message: string, code: number): Output {
  return { text: "", error: `error: ${message}\n`, code };
}

/** One whole run. */
export function run<W extends rt.Machine, V>(
  app: rt.App<W>,
  program: rt.Program<W, V>,
  libraries: readonly rt.Library[],
  bytes: Uint8Array,
  words: readonly string[],
): Output {
  let input: string;
  try {
    input = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true }).decode(bytes);
  } catch {
    return refused("standard input: not UTF-8", 2);
  }
  const rule = app.rules.find((r) => r.triggers.some((t) => t.library === "pipe" && t.name === "piped"));
  if (rule === undefined) return refused(`app ${app.name}: no rule has @on(piped)`, 1);
  const out = new Out();
  const world = program.world({ ...rt.realHandlers(program, libraries), out });
  try {
    const reply = rt.reply(rule, world, [input, words]);
    if (reply.kind === "Err") return refused(rt.failure.show(reply.error).replace(/^fail /, ""), 1);
  } catch (e) {
    if (e instanceof rt.Stop) return refused(e.message, 1);
    throw e;
  }
  return { text: out.all(), error: "", code: 0 };
}

function writeAll(fd: number, text: string): void {
  const bytes = Buffer.from(text, "utf8");
  for (let done = 0; done < bytes.length; ) done += writeSync(fd, bytes, done);
}

/** The process: standard input and argv in, standard output and error and an exit code out. */
export function main<W extends rt.Machine, V>(
  app: rt.App<W>,
  program: rt.Program<W, V>,
  libraries: readonly rt.Library[],
): void {
  const out = run(app, program, libraries, readFileSync(0), process.argv.slice(2));
  writeAll(1, out.text);
  writeAll(2, out.error);
  process.exit(out.code);
}
