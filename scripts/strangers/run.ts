// An app that calls other machines and one that listens, in every language, and strangers who answer and ask as they like.
// README.md says what is asked.
import { mkdirSync, rmSync } from "node:fs";
import { availableParallelism } from "node:os";
import { dirname, join } from "node:path";
import { parseArgs } from "node:util";
import { lastLines } from "../corpus/judge.ts";
import { Pool } from "../corpus/pool.ts";
import { BUILD_LIMITS, capture, endAll } from "../corpus/process.ts";
import { type Program, programs } from "../corpus/programs.ts";
import { alone, appOf, buildApp, placeApp, printApp, type Run, TARGETS, versionsOf } from "../corpus/target.ts";
import { Times } from "../corpus/times.ts";
import { Tree } from "../gate/inputs.ts";
import { toolchain } from "../gate/toolchain.ts";
import { asked } from "../lib/asked.ts";
import { ROOT } from "../lib/files.ts";
import { apart } from "./addresses.ts";
import { App } from "./app.ts";
import { bank } from "./bank.ts";
import { type Certificates, certificates } from "./certificates.ts";
import { doors } from "./doors.ts";
import { hush } from "./hush.ts";
import { answers, judge } from "./judge.ts";
import { locked } from "./locks.ts";
import { long } from "./long.ts";
import { readers } from "./readers.ts";
import { interpreted, table, withoutPermit } from "./requests.ts";

const ALL = Object.keys(TARGETS);
const HELP = `Usage: src/bin/strangers [--long] [${ALL.join("|")}]...

Builds four apps in every language, or in those named. That of src/corpus/app-hooks calls machines that answer as they
like: broken, endless, silent, with the certificate of another. That of src/corpus/app-pays asks a bank for money, whose
answers get lost, and is killed in between. That of src/corpus/app-seats is a server, and is sent what
it should not be. In that of src/corpus/app-hush every value has a label, and none may stand in what it writes by itself.
Each must hear and say what libs/http/README.md says, and all servers read what is made from a seed alike.
C++ is built with AddressSanitizer and UndefinedBehaviorSanitizer.

  --long   asks the servers instead for what takes minutes: who takes an answer slowly, and a thousand who hold back the
           last byte of 1 MiB. As they are built for everybody, for a sanitizer has a memory of its own. On Linux

SPEC_LANG=<binary> prints with that binary. Exit 0 when every app does, 1 otherwise, 2 on usage.`;

const WORK = join(ROOT, "tmp/strangers");
/** One folder is always of one build: with sanitizers or without. */
const LONG = join(ROOT, "tmp/strangers-long");

type Judged = { all: number; wrong: string[] };

/** How many answers of the apps were judged. */
let count = 0;

function programOf(name: string): Program {
  const program = programs(["lir", ...ALL]).find((p) => p.name === name);
  if (program?.runs === undefined) throw new Error(`src/corpus/${name} has no runs.txt`);
  return program;
}

/** Prints an app and builds it in its place; gives its executable, or nothing for one that does not build. */
async function made(run: Run, target: string, program: Program, says: (what: string) => void): Promise<string | undefined> {
  if (program.runs === undefined) throw new Error(`${program.path} has no runs.txt`);
  await printApp(run, target, program, program.runs);
  placeApp(run, target, program);
  const built = await buildApp(run, target, program, program.runs);
  if (typeof built === "string") return built;
  says(built.problems.join("\n  "));
  return undefined;
}

/** An empty folder for the stores of an app. */
function storesOf(run: Run, target: string, name: string): string {
  const stores = join(run.work, "stores", target, name);
  rmSync(stores, { recursive: true, force: true });
  mkdirSync(stores, { recursive: true });
  return stores;
}

/** Prints and builds an app of the corpus and has it judged, given the program and a folder for its stores. */
async function play(
  run: Run,
  target: string,
  name: string,
  judged: (program: string, stores: string) => Promise<Judged>,
): Promise<{ isRight: boolean; built?: string }> {
  const program = programOf(name);
  const says = (what: string) => console.log(`${target}, ${name}: ${what}`);
  const built = await made(run, target, program, says);
  if (built === undefined) return { isRight: false };
  // The tests that the runtimes bring along, and whatever else its language says of the project.
  const own = await capture([join(appOf(run, target, program).built, "bin/check")], BUILD_LIMITS);
  if (own.code !== 0) says(`its own bin/check ends with ${own.code}\n  ${lastLines(own.out + own.err, 40).join("\n  ")}`);
  const { all, wrong } = await judged(built, storesOf(run, target, name)).catch((e: Error) => ({ all: 1, wrong: [e.message] }));
  for (const line of wrong) says(line);
  says(`${all - wrong.length} of ${all}`);
  count += all;
  return { isRight: own.code === 0 && wrong.length === 0, built };
}

/**
 * The project of the app that calls others, asked for its lock, and then its runtime alone, which requests may leave: `open` takes
 * the place of the app it is made from, so that only what differs is built.
 */
async function byItself(run: Run, target: string, open: Program): Promise<boolean> {
  const says = (what: string) => console.log(`${target}, ${open.name} without \`permit\`: ${what}`);
  const { all, wrong } = await answers(async (is) => {
    await locked(appOf(run, target, open).built, target, is);
    const built = await made(run, target, open, says);
    if (built === undefined) return is("it builds", false, true);
    const stores = storesOf(run, target, `${open.name}-without-permit`);
    await table({ app: () => new App(built, stores), is });
  });
  for (const line of wrong) says(line);
  says(`${all - wrong.length} of ${all}`);
  count += all;
  return wrong.length === 0;
}

/** The four apps in one language, one after the other: they are built in one place. That of the server is put into `servers`. */
async function both(run: Run, target: string, shown: Certificates, servers: Map<string, string>, open: Program): Promise<boolean> {
  await versionsOf(TARGETS[target] ?? []);
  const release = await alone(run, target);
  try {
    const calls = await play(run, target, "app-hooks", (program, stores) => judge(program, stores, shown));
    const pays = await play(run, target, "app-pays", (program, stores) => answers((is) => bank(() => new App(program, stores), is)));
    const seats = await play(run, target, "app-seats", doors);
    if (seats.built !== undefined) servers.set(target, seats.built);
    const isAlike = await byItself(run, target, open);
    const quiet = await play(run, target, "app-hush", (program, stores) => answers((is) => hush(program, stores, is)));
    return seats.isRight && calls.isRight && pays.isRight && isAlike && quiet.isRight;
  } finally {
    release();
  }
}

/** The server of one language, asked for what takes minutes. */
async function longer(run: Run, target: string): Promise<boolean> {
  await versionsOf(TARGETS[target] ?? []);
  const release = await alone(run, target);
  try {
    return (await play(run, target, "app-seats", long)).isRight;
  } finally {
    release();
  }
}

async function main(): Promise<number> {
  const { values, positionals } = parseArgs({
    allowPositionals: true,
    options: { help: { type: "boolean", short: "h" }, long: { type: "boolean", default: false } },
  });
  if (values.help) {
    console.log(HELP);
    return 0;
  }
  const unknown = positionals.filter((t) => !ALL.includes(t));
  if (unknown.length > 0) {
    console.error(`src/bin/strangers: no target ${unknown.join(", ")}`);
    return 2;
  }
  const work = values.long ? LONG : WORK;
  mkdirSync(work, { recursive: true });
  const jobs = availableParallelism();
  const run: Run = {
    spec: await toolchain(new Tree()),
    work,
    force: true,
    pool: new Pool(jobs),
    slots: jobs,
    times: new Times(),
    warnings: true,
    sanitized: !values.long,
    counts: [],
    lastTime: () => undefined,
    engine: async () => undefined,
  };
  const targets = positionals.length > 0 ? positionals : ALL;
  if (values.long) {
    // One after the other, for each has more than 1 GiB in memory.
    let isRight = true;
    for (const target of targets) isRight = (await longer(run, target)) && isRight;
    return isRight ? 0 : 1;
  }
  const tables = apart();
  for (const line of tables) console.log(line);
  const shown = certificates(WORK);
  const said = await interpreted(run.spec);
  for (const line of said.wrong) console.log(`the interpreter: ${line}`);
  console.log(`the interpreter, app-hooks: ${said.all - said.wrong.length} of ${said.all} requests`);
  const servers = new Map<string, string>();
  const open = withoutPermit(programOf("app-hooks"), WORK);
  const all = Promise.all(targets.map((target) => both(run, target, shown, servers, open)));
  const right = await all.finally(() => rmSync(dirname(open.path), { recursive: true }));
  right.push(said.wrong.length === 0);
  if (servers.size > 1) {
    const { all, wrong } = await readers(servers, WORK);
    for (const line of wrong.slice(0, 20)) console.log(`not read alike: ${line}`);
    console.log(`${[...servers.keys()].join(", ")}: ${all - wrong.length} of ${all} requests are read alike`);
    right.push(wrong.length === 0);
    asked(all, "requests to every server");
  }
  asked(count, "answers of app-hooks, app-pays, app-seats and app-hush");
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
