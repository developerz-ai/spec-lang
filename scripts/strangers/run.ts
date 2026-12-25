// An app that calls other machines and one that listens, in every language, and strangers who answer and ask as they like.
// README.md says what is asked.
import { mkdirSync, rmSync } from "node:fs";
import { availableParallelism } from "node:os";
import { join } from "node:path";
import { parseArgs } from "node:util";
import { lastLines } from "../corpus/judge.ts";
import { Pool } from "../corpus/pool.ts";
import { BUILD_LIMITS, capture, endAll } from "../corpus/process.ts";
import { programs } from "../corpus/programs.ts";
import { alone, appOf, buildApp, placeApp, printApp, type Run, TARGETS, versionsOf } from "../corpus/target.ts";
import { Times } from "../corpus/times.ts";
import { Tree } from "../gate/inputs.ts";
import { toolchain } from "../gate/toolchain.ts";
import { ROOT } from "../lib/files.ts";
import { apart } from "./addresses.ts";
import { type Certificates, certificates } from "./certificates.ts";
import { doors } from "./doors.ts";
import { judge } from "./judge.ts";
import { readers } from "./readers.ts";

const ALL = Object.keys(TARGETS);
const HELP = `Usage: src/bin/strangers [${ALL.join("|")}]...

Builds two apps in every language, or in those named. That of src/corpus/app-hooks calls machines that answer as they
like: broken, endless, silent, with the certificate of another. That of src/corpus/app-seats is a server, and is sent what
it should not be. Each must hear and say what libs/http/README.md says, and all of them read what is made from a seed alike.
C++ is built with AddressSanitizer and UndefinedBehaviorSanitizer.

SPEC_LANG=<binary> prints with that binary. Exit 0 when every app does, 1 otherwise, 2 on usage.`;

const WORK = join(ROOT, "tmp/strangers");

type Judged = { all: number; wrong: string[] };

/** Prints and builds an app of the corpus and has it judged, given the program and a folder for its stores. */
async function play(
  run: Run,
  target: string,
  name: string,
  judged: (program: string, stores: string) => Promise<Judged>,
): Promise<{ isRight: boolean; built?: string }> {
  const program = programs(["lir", ...ALL]).find((p) => p.name === name);
  if (program?.runs === undefined) throw new Error(`src/corpus/${name} has no runs.txt`);
  const says = (what: string) => console.log(`${target}, ${name}: ${what}`);
  await printApp(run, target, program, program.runs);
  placeApp(run, target, program);
  const built = await buildApp(run, target, program, program.runs);
  if (typeof built !== "string") {
    says(built.problems.join("\n  "));
    return { isRight: false };
  }
  // The tests that the runtimes bring along, and whatever else its language says of the project.
  const own = await capture([join(appOf(run, target, program).built, "bin/check")], BUILD_LIMITS);
  if (own.code !== 0) says(`its own bin/check ends with ${own.code}\n  ${lastLines(own.out + own.err, 40).join("\n  ")}`);
  const stores = join(WORK, "stores", target, name);
  rmSync(stores, { recursive: true, force: true });
  mkdirSync(stores, { recursive: true });
  const { all, wrong } = await judged(built, stores);
  for (const line of wrong) says(line);
  says(`${all - wrong.length} of ${all}`);
  return { isRight: own.code === 0 && wrong.length === 0, built };
}

/** Both apps in one language, one after the other: they are built in one place. That of the server is put into `servers`. */
async function both(run: Run, target: string, shown: Certificates, servers: Map<string, string>): Promise<boolean> {
  await versionsOf(TARGETS[target] ?? []);
  const release = await alone(run, target);
  try {
    const calls = await play(run, target, "app-hooks", (program, stores) => judge(program, stores, shown));
    const seats = await play(run, target, "app-seats", doors);
    if (seats.built !== undefined) servers.set(target, seats.built);
    return seats.isRight && calls.isRight;
  } finally {
    release();
  }
}

async function main(): Promise<number> {
  const { values, positionals } = parseArgs({ allowPositionals: true, options: { help: { type: "boolean", short: "h" } } });
  if (values.help) {
    console.log(HELP);
    return 0;
  }
  const unknown = positionals.filter((t) => !ALL.includes(t));
  if (unknown.length > 0) {
    console.error(`src/bin/strangers: no target ${unknown.join(", ")}`);
    return 2;
  }
  mkdirSync(WORK, { recursive: true });
  const jobs = availableParallelism();
  const run: Run = {
    spec: await toolchain(new Tree()),
    work: WORK,
    force: true,
    pool: new Pool(jobs),
    slots: jobs,
    times: new Times(),
    warnings: true,
    sanitized: true,
    counts: [],
    lastTime: () => undefined,
    engine: async () => undefined,
  };
  const tables = apart();
  for (const line of tables) console.log(line);
  const shown = certificates(WORK);
  const servers = new Map<string, string>();
  const targets = positionals.length > 0 ? positionals : ALL;
  const right = await Promise.all(targets.map((target) => both(run, target, shown, servers)));
  if (servers.size > 1) {
    const { all, wrong } = await readers(servers, WORK);
    for (const line of wrong.slice(0, 20)) console.log(`not read alike: ${line}`);
    console.log(`${[...servers.keys()].join(", ")}: ${all - wrong.length} of ${all} requests are read alike`);
    right.push(wrong.length === 0);
  }
  return tables.length === 0 && right.every(Boolean) ? 0 : 1;
}

if (import.meta.main) {
  for (const signal of ["SIGINT", "SIGTERM"] as const)
    process.on(signal, () => {
      endAll();
      process.exit(130);
    });
  try {
    process.exit(await main());
  } catch (e) {
    endAll();
    const error = e as Error & { code?: string };
    console.error(`src/bin/strangers: ${error.message}`);
    process.exit(error.code?.startsWith("ERR_PARSE_ARGS") ? 2 : 1);
  }
}
