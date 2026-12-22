// The `peer` library's runtime for TypeScript (libs/peer/real/ts): a program that answers lines until its input ends.
// A line is a command of the app and its arguments, with a tab between them. Each line the rule sent comes back after
// `> `, then `ok`, or `no <why>` when it was refused; the store holds the new world before the first of them.

import { createInterface } from "node:readline";
import type * as rt from "../../runtime/index.ts";
import { run } from "../cli/main.ts";

function answer(ran: ReturnType<typeof run>): string {
  if (ran.code !== 0) return `no ${(ran.stderr.split("\n")[0] ?? "").replace(/^error: /, "")}\n`;
  const said = ran.stdout.split("\n").slice(0, -1);
  return `${said.map((line) => `> ${line}\n`).join("")}ok\n`;
}

/** `@bin("raft")`, as the `cli` runtime names the store's variable after it. */
function bin(app: rt.App<never>): string {
  const name = app.notes.find((n) => n.library === "cli" && n.name === "bin")?.args[0]?.value;
  return (name?.kind === "text" ? name.value : app.name).toUpperCase();
}

/** The process: its one argument, when there is one, is where the store is. */
function main<W extends rt.Machine, V>(
  app: rt.App<W>,
  program: rt.Program<W, V>,
  libraries: readonly rt.Library[],
): void {
  const store = process.argv[2];
  const env = store === undefined ? process.env : { ...process.env, [`${bin(app)}_STORE`]: store };
  createInterface({ input: process.stdin }).on("line", (line) => {
    process.stdout.write(answer(run(app, program, libraries, line.split("\t"), env)));
  });
}

export const peer: rt.Library = { name: "peer", main };
