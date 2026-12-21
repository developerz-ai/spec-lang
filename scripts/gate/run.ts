// The gate: runs the legs whose inputs changed since they were last green. Usage: bin/check --help
import { appendFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, relative } from "node:path";
import { parseArgs } from "node:util";
import { ROOT } from "../lib/files.ts";
import { Tree } from "./inputs.ts";
import { LEGS, type Leg, select, UsageError } from "./legs.ts";
import { toolchain } from "./toolchain.ts";
import { isGreen, markGreen } from "./verdicts.ts";

const HELP = `Usage: bin/check [leg|area]... [--list] [--force] [--jobs N] [--verbose]

The gate. Runs every leg, or the legs and areas (docs, src, pocs) named, and skips a leg whose inputs have not
changed since it was last green. CI runs the same legs from the same table (scripts/gate/legs.ts).

  --list      every leg: what it proves, and whether it would run now
  --force     run the legs even when they are known green
  --jobs N    legs at once (default 2; each leg already uses every core)
  --verbose   stream each leg's output (one leg at a time) instead of keeping it in tmp/gate/logs/

Exit 0 when every leg is green, 1 when one is red, 2 on usage.`;

const LOGS = join(ROOT, "tmp/gate/logs");
const TAIL = 60;

const bold = (s: string) => (process.stdout.isTTY ? `\x1b[1m${s}\x1b[0m` : s);
const seconds = (ms: number) => `${(ms / 1000).toFixed(1)}s`;

type Result = { leg: Leg; ok: boolean; ms: number; log: string };

async function runLeg(leg: Leg, env: Record<string, string | undefined>, verbose: boolean): Promise<Result> {
  const started = performance.now();
  const log = join(LOGS, `${leg.name}.log`);
  writeFileSync(log, "");
  const keep = async (from: ReadableStream<Uint8Array>) => {
    for await (const chunk of from) {
      appendFileSync(log, chunk);
      if (verbose) process.stdout.write(chunk);
    }
  };
  let ok = true;
  for (const command of leg.run) {
    appendFileSync(log, `$ ${command}\n`);
    if (verbose) console.log(bold(`$ ${command}`));
    const child = Bun.spawn(["bash", "-c", `set -euo pipefail; ${command}`], { cwd: ROOT, env, stdout: "pipe", stderr: "pipe" });
    await Promise.all([keep(child.stdout), keep(child.stderr)]);
    ok = (await child.exited) === 0;
    if (!ok) break;
  }
  return { leg, ok, ms: performance.now() - started, log };
}

function report(r: Result, verbose: boolean): void {
  console.log(`${r.ok ? "✔" : "✗"} ${bold(r.leg.name)} ${seconds(r.ms)}`);
  if (r.ok || verbose) return;
  const lines = readFileSync(r.log, "utf8").trimEnd().split("\n");
  console.log(
    lines
      .slice(-TAIL)
      .map((l) => `  ${l}`)
      .join("\n"),
  );
  console.log(`  log: ${relative(process.cwd(), r.log)}   again: bin/check ${r.leg.name}`);
}

async function main(): Promise<number> {
  const { values, positionals } = parseArgs({
    allowPositionals: true,
    options: {
      help: { type: "boolean", short: "h" },
      list: { type: "boolean" },
      force: { type: "boolean" },
      verbose: { type: "boolean" },
      jobs: { type: "string", default: "2" },
    },
  });
  if (values.help) {
    console.log(HELP);
    return 0;
  }
  const jobs = Number(values.jobs);
  if (!Number.isInteger(jobs) || jobs < 1) throw new UsageError(`--jobs ${values.jobs}: a whole number from 1`);

  const legs = select(positionals);
  const tree = new Tree();
  const hashes = new Map(legs.map((l) => [l.name, tree.leg(l)]));
  const hashOf = (l: Leg) => hashes.get(l.name) as string;
  if (values.list) {
    const width = Math.max(...LEGS.map((l) => l.name.length));
    for (const l of legs) console.log(`${isGreen(l.name, hashOf(l)) ? "green" : "run  "}  ${l.name.padEnd(width)}  ${l.about}`);
    return 0;
  }

  const due = values.force ? legs : legs.filter((l) => !isGreen(l.name, hashOf(l)));
  const known = legs.filter((l) => !due.includes(l));
  if (known.length > 0) console.log(`✔ unchanged since green: ${known.map((l) => l.name).join(", ")}`);
  if (due.length === 0) return 0;

  mkdirSync(LOGS, { recursive: true });
  const env: Record<string, string | undefined> = { ...process.env };
  if (due.some((l) => l.tools.includes("compiler"))) env.SPEC_LANG = toolchain(tree);

  const queue = [...due];
  const results: Result[] = [];
  const worker = async () => {
    for (let leg = queue.shift(); leg !== undefined; leg = queue.shift()) {
      const r = await runLeg(leg, env, values.verbose === true);
      results.push(r);
      report(r, values.verbose === true);
      if (!r.ok) continue;
      // A verdict belongs to the files the leg read: if they moved while it ran, it proves nothing about either state.
      if (new Tree().leg(leg) === hashOf(leg)) markGreen(leg.name, hashOf(leg));
      else console.log(`  ${leg.name}: its inputs changed while it ran, so this green is not remembered`);
    }
  };
  await Promise.all(Array.from({ length: values.verbose ? 1 : jobs }, worker));

  const red = results.filter((r) => !r.ok).map((r) => r.leg.name);
  if (red.length > 0) console.log(bold(`red: ${red.join(", ")}`));
  return red.length > 0 ? 1 : 0;
}

if (import.meta.main) {
  try {
    process.exit(await main());
  } catch (e) {
    const error = e as Error & { code?: string };
    console.error(`bin/check: ${error.message}`);
    process.exit(error instanceof UsageError || error.code?.startsWith("ERR_PARSE_ARGS") ? 2 : 1);
  }
}
