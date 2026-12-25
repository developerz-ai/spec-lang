// The gate: runs the legs whose inputs changed since they were last green. Usage: bin/check --help
import { appendFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, relative } from "node:path";
import { parseArgs } from "node:util";
import { ROOT } from "../lib/files.ts";
import { inFront } from "../lib/front.ts";
import { goesFirst } from "../lib/memory.ts";
import { again, redIn, triedTwice } from "./again.ts";
import { annotation } from "./annotation.ts";
import { each } from "./each.ts";
import { shardOf, Tree } from "./inputs.ts";
import { asked, isQuick, type Leg, lacking, select, UsageError } from "./legs.ts";
import { Progress } from "./progress.ts";
import { leftBehind, Scratch } from "./scratch.ts";
import { type Item, redOf, soonest, together } from "./together.ts";
import { toolchain } from "./toolchain.ts";
import { isGreen, lastGreen, markGreen, noteGreen, why } from "./verdicts.ts";

const HELP = `Usage: bin/check [leg|area]... [--fix] [--list] [--force] [--jobs N] [--verbose]

The gate. Runs every leg, or the legs and areas (docs, scripts, queue, src, pocs, editors, play, site) named, and skips a leg whose inputs
have not changed since it was last green. It says first what will run and which files are the reason, and at a failure
the one command that repeats it. The shortest legs run first, beside the longest one, and the toolchain is built meanwhile.
CI runs the same legs from the same table (scripts/gate/legs.ts); one that needs a tool this machine lacks is left to it,
unless it is named.

  --fix       first let the tools mend what they can of the legs that will run: layouts, printed code
  --list      every leg: what it proves, and whether and why it would run now; with --fix it mends first, and the toolchain
              is built when that is what mends; with --result those that would run are in F as \`due\`
  --green     runs nothing: the legs named are green for the files as they are, somebody else has run them on the same ones
  --force     run the legs even when they are known green
  --front     ahead of what else the machine does: in a systemd group with six times the weight of the others
  --jobs N    legs at once (default 2, and 1 with --verbose; each leg already uses every core)
  --verbose   show all that a leg says and not only the end of what is red: as it comes, or with --jobs at the leg's end
  --landing   the legs the queue asks before a landing (scripts/queue/), of those named
  --changed F the files the landing changes, a line each in F: legs that are asked for some files only
  --quick     those that take seconds and build nothing, of those named
  --known F   stop at the first leg with something red that F, a list in JSON, does not name
  --result F  also write to F, as JSON, which legs came to their end and what is red:
              {"asked": [leg..], "red": [{"leg": .., "failed": [..], "log": ..}], "mended": [file..]}

Exit 0 when every leg is green, 1 when one is red, 2 on usage.`;

const LOGS = join(ROOT, "tmp/gate/logs");
/** What node compiled of its programs, tsc among them: a cache that is meant to stay, and would else lie in TMPDIR. */
const NODE_CACHE = join(ROOT, "tmp/gate/node");
const TAIL = 60;
/** What is asked after the last command of a leg. */
const IS_EMPTY = '[ -z "$(ls -A "$TMPDIR")" ]';

const bold = (s: string) => (process.stdout.isTTY ? `\x1b[1m${s}\x1b[0m` : s);
const seconds = (ms: number) => `${(ms / 1000).toFixed(1)}s`;

/** `failed`: the command that ended a red item. */
type Result = { item: Item; failed?: string; ms: number; log: string };
/** What a red leg is told to `--result`. */
export type Red = { leg: string; failed: string[]; log: string };
type Env = Record<string, string | undefined>;

const logOf = ({ name }: Item): string => join(LOGS, `${name}.log`);

export async function run(item: Item, env: Env, scratch: Scratch, verbose: boolean): Promise<Result> {
  const started = performance.now();
  const log = logOf(item);
  mkdirSync(LOGS, { recursive: true });
  writeFileSync(log, "");
  const keep = async (from: ReadableStream<Uint8Array>) => {
    for await (const chunk of from) {
      appendFileSync(log, chunk);
      if (verbose) process.stdout.write(chunk);
    }
  };
  const own = { ...env, SHARD: shardOf(item.legs[0] as Leg), TMPDIR: scratch.of(item.name), NODE_COMPILE_CACHE: NODE_CACHE };
  const ended = (failed?: string): Result => ({ item, failed, ms: performance.now() - started, log });
  for (const command of item.run) {
    appendFileSync(log, `$ ${command}\n`);
    if (verbose) console.log(bold(`$ ${command}`));
    const child = Bun.spawn(["bash", "-c", `set -euo pipefail; ${command}`], { cwd: ROOT, env: own, stdout: "pipe", stderr: "pipe" });
    await Promise.all([keep(child.stdout), keep(child.stderr)]);
    if ((await child.exited) === 0) continue;
    scratch.end(item.name);
    return ended(command);
  }
  const left = scratch.end(item.name);
  if (left.length === 0) return ended();
  const told = leftBehind(left);
  appendFileSync(log, told);
  if (verbose) process.stdout.write(told);
  return ended(IS_EMPTY);
}

/** A log without the colours of the tools. */
// biome-ignore lint/suspicious/noControlCharactersInRegex: they are what is taken out
const plain = (log: string): string => readFileSync(log, "utf8").replace(/\x1b\[[0-9;]*[A-Za-z]/g, "");

/** Lets the tools mend what they can of the legs that would run. A tool that fails says so, and the leg says it again. */
function mend(legs: Leg[]): void {
  const tree = new Tree();
  for (const l of legs.filter((l) => l.fix && !isGreen(l.name, tree.leg(l)))) {
    for (const command of l.fix ?? []) {
      const { exitCode, stdout, stderr } = Bun.spawnSync(["bash", "-c", `set -euo pipefail; ${command}`], { cwd: ROOT });
      if (exitCode === 0) continue;
      console.log(`✗ ${command}\n${`${stdout}${stderr}`.trimEnd().split("\n").slice(-12).join("\n")}`);
    }
  }
}

/** The files that were changed, made or taken away since. */
function since(before: Record<string, string>, globs?: string[]): string[] {
  const now = new Tree().hashes(globs);
  return Object.keys({ ...before, ...now }).filter((file) => before[file] !== now[file]);
}

function report({ item, failed, ms, log }: Result, verbose: boolean): string {
  const names = ({ legs }: Pick<Item, "legs">): string => legs.map((l) => l.name).join(" ");
  if (failed === undefined) return `✔ ${bold(names(item))} ${seconds(ms)}`;
  const text = plain(log);
  const tail = verbose ? [] : text.trimEnd().split("\n").slice(-TAIL);
  return [
    `✗ ${bold(names({ legs: redOf(item, text).map((r) => r.leg) }))} ${seconds(ms)}`,
    ...tail.map((l) => `  ${l}`),
    `  log: ${relative(process.cwd(), log)}`,
    `  again: ${bold(again(names(item), failed, text))}`,
  ].join("\n");
}

function list(legs: Leg[], due: Set<Leg>, reason: (leg: Leg) => string): void {
  const width = Math.max(...legs.map((l) => l.name.length));
  for (const l of legs) {
    console.log(`${due.has(l) ? "run  " : "green"}  ${l.name.padEnd(width)}  ${l.about}`);
    if (due.has(l)) console.log(`${" ".repeat(width + 9)}because: ${reason(l)}`);
  }
}

async function main(): Promise<number> {
  const { values, positionals } = parseArgs({
    allowPositionals: true,
    options: {
      help: { type: "boolean", short: "h" },
      list: { type: "boolean" },
      force: { type: "boolean" },
      green: { type: "boolean" },
      verbose: { type: "boolean", default: false },
      jobs: { type: "string" },
      fix: { type: "boolean" },
      front: { type: "boolean" },
      landing: { type: "boolean" },
      changed: { type: "string" },
      known: { type: "string" },
      quick: { type: "boolean" },
      result: { type: "string" },
    },
  });
  if (values.help) {
    console.log(HELP);
    return 0;
  }
  if (values.front) {
    const { command, without } = inFront([process.execPath, import.meta.path, ...process.argv.slice(2).filter((a) => a !== "--front")]);
    if (without) console.log(without);
    return await Bun.spawn(command, { stdio: ["inherit", "inherit", "inherit"] }).exited;
  }
  const jobs = Number(values.jobs ?? (values.verbose ? 1 : 2));
  const streams = values.verbose && jobs === 1;
  if (!Number.isInteger(jobs) || jobs < 1) throw new UsageError(`--jobs ${values.jobs}: a whole number from 1`);

  const changed = values.changed === undefined ? undefined : readFileSync(values.changed, "utf8").split("\n").filter(Boolean);
  const wanted = select(positionals).filter((l) => (!values.landing || asked(l, changed)) && (isQuick(l) || !values.quick));
  const isLeft = (l: Leg) => !values.landing && !positionals.includes(l.name) && lacking(l) !== undefined;
  const [legs, left] = [wanted.filter((l) => !isLeft(l)), wanted.filter(isLeft)];
  if (left.length > 0)
    console.log(`left to CI, for what is not on this machine: ${left.map((l) => `${l.name} (${lacking(l)})`).join(", ")}`);
  const before = values.fix ? new Tree() : undefined;
  const start = before?.hashes() ?? {};
  if (before) mend(legs);
  const mended = before ? since(start) : [];
  const tree = new Tree();
  const hashes = new Map(legs.map((l) => [l, tree.leg(l)]));
  const hashOf = (l: Leg) => hashes.get(l) as string;
  const due = legs.filter((l) => values.force || !isGreen(l.name, hashOf(l)));
  const reason = (l: Leg) => (isGreen(l.name, hashOf(l)) ? "--force" : why(lastGreen(l.name), tree.of(l)));
  const unchanged = legs.filter((l) => !due.includes(l));
  if (values.list) {
    // One that does not build has mended nothing, and says so here rather than wherever these legs will run.
    if (values.fix && due.some((l) => l.fix && l.tools.includes("compiler") && !isGreen(l.name, hashOf(l)))) await toolchain(tree);
    list(legs, new Set(due), reason);
    if (values.result) {
      const known = { asked: unchanged.map((l) => l.name), red: [], flaky: [], mended, due: due.map((l) => l.name) };
      writeFileSync(values.result, JSON.stringify(known));
    }
    return 0;
  }
  if (values.green) {
    for (const l of due) {
      markGreen(l.name, hashOf(l));
      noteGreen(l.name, { files: tree.of(l), ms: lastGreen(l.name)?.ms ?? l.seconds * 1000 });
    }
    return 0;
  }

  if (unchanged.length > 0) console.log(`✔ unchanged since green: ${unchanged.map((l) => l.name).join(", ")}`);
  const red: Red[] = [];
  const reds: Result[] = [];
  const flaky: string[] = [];
  const answered = new Set(unchanged.map((l) => l.name));
  let latest = "";
  const finish = (): number => {
    // Whoever reads the end of the log, a person or bin/try, finds there what is red, not what was green after it.
    if (values.verbose) for (const r of reds.filter((r) => r.item.name !== latest)) console.log(report(r, false));
    const mends = legs.flatMap((l) => l.mends ?? []);
    if (before && mends.length > 0) mended.push(...since(before.hashes(mends), mends).filter((file) => !mended.includes(file)));
    if (values.result) writeFileSync(values.result, JSON.stringify({ asked: [...answered], red, flaky, mended }));
    if (red.length > 0) console.log(bold(`red: ${red.map((r) => r.leg).join(", ")}`));
    return red.length > 0 ? 1 : 0;
  };
  if (due.length === 0) return finish();
  const width = Math.max(...due.map((l) => l.name.length));
  for (const l of due) {
    const last = lastGreen(l.name);
    console.log(`▸ ${l.name.padEnd(width)}  ${last ? `${seconds(last.ms)} last time, for ` : ""}${reason(l)}`);
  }

  const env: Env = { ...process.env, FIX: values.fix ? "1" : undefined };
  const scratch = new Scratch();
  const items = together(due);
  const progress = new Progress(items.length, values.verbose);
  // It is built while the legs that ask nothing of it run.
  let unbuilt: Error | undefined;
  const spec = due.some((l) => l.tools.includes("compiler"))
    ? toolchain(tree).catch((e: Error) => {
        unbuilt = e;
        progress.say(`✗ ${e.message}`);
      })
    : undefined;
  const known = values.known === undefined ? undefined : new Set(JSON.parse(readFileSync(values.known, "utf8")) as string[]);
  const order = soonest(items, jobs, (leg) => lastGreen(leg.name)?.ms);
  await each(order, jobs, async (item) => {
    const own = item.legs.some((l) => l.tools.includes("compiler")) ? { ...env, SPEC_LANG: (await spec) ?? undefined } : env;
    if (own !== env && unbuilt) return "no more";
    progress.start(item.name, logOf(item), item.legs.length > 1 ? undefined : lastGreen(item.name)?.ms);
    latest = item.name;
    const r = await run(item, own, scratch, streams);
    if (values.verbose && !streams) progress.say(readFileSync(r.log, "utf8"));
    progress.end(item.name, report(r, values.verbose));
    const log = plain(r.log);
    flaky.push(...triedTwice(log));
    const wrong = r.failed === undefined ? [] : redOf(item, log);
    if (wrong.length > 0) {
      reds.push(r);
      if (process.env.GITHUB_ACTIONS) console.log(annotation(wrong, again(item.name, r.failed ?? "", log), log));
    }
    red.push(...wrong.map(({ leg, failed }) => ({ leg: leg.name, failed, log: r.log })));
    const now = new Tree();
    for (const leg of item.legs) {
      answered.add(leg.name);
      if (wrong.some((w) => w.leg === leg)) continue;
      // A verdict belongs to the files the leg read: if they moved while it ran, it proves nothing about either state.
      if (now.leg(leg) === hashOf(leg)) {
        markGreen(leg.name, hashOf(leg));
        noteGreen(leg.name, { files: tree.of(leg), ms: item.legs.length > 1 ? (lastGreen(leg.name)?.ms ?? leg.seconds * 1000) : r.ms });
      } else progress.say(`  ${leg.name}: its inputs changed while it ran, so this green is not remembered`);
    }
    return known && red.flatMap(redIn).some((name) => !known.has(name)) ? "enough" : "go on";
  });
  progress.stop();
  if (unbuilt) throw unbuilt;
  return finish();
}

if (import.meta.main) {
  goesFirst();
  try {
    process.exit(await main());
  } catch (e) {
    const error = e as Error & { code?: string };
    console.error(`bin/check: ${error.message}`);
    process.exit(error instanceof UsageError || error.code?.startsWith("ERR_PARSE_ARGS") ? 2 : 1);
  }
}
