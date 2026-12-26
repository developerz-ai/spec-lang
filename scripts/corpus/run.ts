// The judge of the compiler (docs/decisions/009-one-compiler-any-language.md): for every program of the corpus, every
// check must have the same status and the same digest from the engine, the LIR evaluator and each printer's output.
// Usage: src/bin/corpus --help. What a side reports and what a printed project does: README.md.
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { availableParallelism } from "node:os";
import { join } from "node:path";
import { parseArgs } from "node:util";
import { Tree } from "../gate/inputs.ts";
import { APART, compilerWithout, PRINTERS } from "../gate/sources.ts";
import { binaryPath, toolchain } from "../gate/toolchain.ts";
import { asked } from "../lib/asked.ts";
import { ROOT } from "../lib/files.ts";
import { lock } from "../lib/lock.ts";
import { keep } from "./files.ts";
import { entryOf, INDEX, indexed } from "./index.ts";
import { type Checks, codesOf, engineChecks, lastLines, refusalProblems, runs, sideChecks, unexpected, warnsOfNothing } from "./judge.ts";
import { judgeMixed, MIXED, MIXED_TOOLS } from "./mixed.ts";
import { overtaken, takeOut } from "./overtaken.ts";
import { Pool } from "./pool.ts";
import { capture, endAll, type Ran } from "./process.ts";
import { type Program, part, programs, STRICT } from "./programs.ts";
import { replyOf, stoppedBy } from "./reply.ts";
import { against, type Engine, judgeTarget, type Side, TARGETS, unjudged, versionsOf } from "./target.ts";
import { Times } from "./times.ts";

const SIDES = [...Object.keys(TARGETS), MIXED];

const HELP = `Usage: src/bin/corpus [program]... [--target ${SIDES.join("|")}]... [--shard I/N] [--table] [--times] [--fix] [--index] [--force] [--jobs N]

Runs every check of every program on the engine, the LIR evaluator and each target's printed code, and compares them.
A program is a directory of src/corpus/, libs-text for the suite in libs/text/tests, or a POC by its folder in
pocs/; none named: all of them.

  --target T   judge only this printer (repeatable; default: all). ${MIXED}: the apps with a kills.txt, every language in
               turn on one store
  --shard I/N  part I, from 1, of N parts of about the same work: every program is in one of them
  --table      one row per program, also when everything agrees
  --times      CPU seconds per side: printing, building, running, and the longest runs
  --fix        when nothing is wrong but that sides run what \`refused\` says they refuse: take those lines out, judge again
  --index      writes the rows of these programs in the index, src/corpus/README.md: a new one has the first sentence of its program
  --force      ask every side again, also where the answer is already known
  --jobs N     check runs at once (default: every core; a build is parallel itself)

SPEC_LANG=<binary> judges that binary. Exit 0 when all agree and the engine is as each program says, 1 otherwise,
2 on usage.`;

const WORK = join(ROOT, "tmp/corpus");
/** Beside the results, which CI keeps between runs: what the last run of each program cost, longest first next time. */
const COSTS = join(WORK, "results/costs.json");

type Verdict = { program: Program; engine: Engine; red: string[]; sides: Side[] };
type Costs = Record<string, Record<string, number>>;
const BUSY = "not judged: the machine was busy";

/** Run a command whose output depends only on `key`, or read what it printed last time. Only a usable output is kept. */
async function remembered(
  side: string,
  key: string,
  force: boolean,
  ask: () => Promise<Ran>,
  usable: (r: Ran) => boolean,
): Promise<{ out: string; err: string; known: boolean; busy: boolean }> {
  const kept = join(WORK, "results", side, `${key}.jsonl`);
  const known = () => (!force && existsSync(kept) ? { out: readFileSync(kept, "utf8"), err: "", known: true, busy: false } : undefined);
  const before = known();
  if (before) return before;
  // The judge of another language beside this one has the same question.
  const release = await lock(`${kept}.lock`, () => {});
  try {
    const meanwhile = known();
    if (meanwhile) return meanwhile;
    const ran = await ask();
    if (ran.ended === undefined && usable(ran)) keep(kept, ran.out);
    return { out: ran.out, err: ran.err, known: false, busy: ran.ended === "clock" };
  } finally {
    release();
  }
}

function count(engine: Checks): string {
  const n = { pass: 0, fail: 0, blocked: 0 };
  for (const { status } of engine.values()) n[status]++;
  return [`${n.pass} pass`, n.blocked ? `${n.blocked} blocked` : "", n.fail ? `${n.fail} fail` : ""].filter(Boolean).join(", ");
}

function verdictOf(s: Side): string {
  if (s.outcome === "unjudged") return "not judged";
  if (s.problems.length > 0) return "DISAGREES";
  return s.outcome === "refused" ? "refuses" : "agrees";
}

function table(verdicts: Verdict[]): string {
  const width = Math.max(...verdicts.map((v) => v.program.name.length));
  const row = (v: Verdict) =>
    [
      v.program.name.padEnd(width),
      (v.engine === undefined ? "not judged" : v.red.length > 0 ? "RED" : count(v.engine)).padEnd(20),
      ...v.sides.map((s) => `${s.name} ${verdictOf(s)}`),
    ].join("  ");
  return verdicts.map(row).join("\n");
}

/** Everything that is wrong, program by program, then one line per side. */
function report(verdicts: Verdict[], sides: string[]): string {
  const shown = (lines: string[]) => {
    const head = lines.slice(0, 26);
    if (lines.length > head.length) head.push(`and ${lines.length - head.length} more`);
    return head.map((l) => `  ${l}`).join("\n");
  };
  const out = verdicts.flatMap((v) => [
    ...(v.red.length > 0
      ? [`\n${v.program.name}: the engine is ${v.engine === undefined ? "not judged" : "not as the program says"}\n${shown(v.red)}`]
      : []),
    ...v.sides.filter((s) => s.problems.length > 0).map((s) => `\n${v.program.name}, ${s.name}:\n${shown(s.problems)}`),
  ]);
  const heard = verdicts.filter((v) => v.engine !== undefined);
  const checks = heard.reduce((n, v) => n + (v.engine?.size ?? 0), 0);
  const good = heard.filter((v) => v.red.length === 0).length;
  const missed = verdicts.length - heard.length;
  const note = missed > 0 ? ` (${missed} ${BUSY})` : "";
  out.push(`engine: as each program says on ${good} of ${heard.length} programs, ${checks} checks${note}`);
  for (const name of sides) {
    const all = verdicts.flatMap((v) => v.sides.filter((s) => s.name === name));
    const count = (outcome: Side["outcome"]) => all.filter((s) => s.outcome === outcome).length;
    const asked = all.filter((s) => s.outcome !== "refused" && s.outcome !== "unjudged");
    const notes = [
      count("refused") > 0 ? `refuses ${count("refused")}` : "",
      count("unjudged") > 0 ? `${count("unjudged")} ${BUSY}` : "",
      count("known") > 0 ? `${count("known")} unchanged` : "",
    ].filter(Boolean);
    const agrees = asked.filter((s) => s.problems.length === 0).length;
    out.push(`${name}: agrees on ${agrees} of ${asked.length}${notes.length > 0 ? ` (${notes.join(", ")})` : ""}`);
  }
  return out.join("\n");
}

/**
 * Whether the index has each program of the corpus that was judged, with its count; with `write` it has them now. Not under
 * --fix, which the queue asks of twelve parts at a time: each would send back a file of its own.
 */
function heldIndex(verdicts: Verdict[], write: boolean): boolean {
  const judged = verdicts.flatMap(({ program, engine }) =>
    engine !== undefined && program.path.startsWith("src/corpus/") ? [entryOf(program, engine)] : [],
  );
  const file = join(ROOT, INDEX);
  const { text, wrong } = indexed(readFileSync(file, "utf8"), judged);
  if (write && wrong.length > 0) writeFileSync(file, text);
  for (const { name, says } of wrong)
    console.log(write ? `${INDEX}: ${name}: ${says}: written` : `\n${name}: the index is not as the program says\n  ${INDEX}: ${says}`);
  if (!write && wrong.length > 0) console.log(`\nsrc/bin/corpus --index ${wrong.map((w) => w.name).join(" ")}   # writes that`);
  return write || wrong.length === 0;
}

async function main(): Promise<number> {
  const began = performance.now();
  const { values, positionals } = parseArgs({
    allowPositionals: true,
    options: {
      help: { type: "boolean", short: "h" },
      target: { type: "string", multiple: true, default: SIDES },
      table: { type: "boolean" },
      times: { type: "boolean" },
      fix: { type: "boolean" },
      index: { type: "boolean" },
      force: { type: "boolean", default: false },
      shard: { type: "string", default: "1/1" },
      jobs: { type: "string", default: String(availableParallelism()) },
    },
  });
  if (values.help) {
    console.log(HELP);
    return 0;
  }
  const all = programs(["lir", ...Object.keys(TARGETS)]);
  const jobs = Number(values.jobs);
  const [i = 0, n = 0] = /^\d+\/\d+$/.test(values.shard) ? values.shard.split("/").map(Number) : [];
  const wrong = [
    ...(i >= 1 && i <= n ? [] : [`--shard ${values.shard}`]),
    ...positionals.filter((n) => !all.some((p) => p.name === n)).map((n) => `no program ${n}`),
    ...values.target.filter((t) => !SIDES.includes(t)).map((t) => `no target ${t}`),
    ...(Number.isInteger(jobs) && jobs >= 1 ? [] : [`--jobs ${values.jobs}`]),
  ];
  if (wrong.length > 0) {
    console.error(`src/bin/corpus: ${wrong.join("; ")}`);
    return 2;
  }
  const targets = [...new Set(values.target)];
  // Of a program without a kills.txt the apps have nothing to say.
  const able = targets.every((t) => t === MIXED) ? all.filter((p) => p.kills !== undefined) : all;
  const named = positionals.length > 0 ? able.filter((p) => positionals.includes(p.name)) : able;
  const wanted = part(named, i, n);
  if (wanted.length === 0) {
    const why = targets.every((t) => t === MIXED) ? "none of them has a kills.txt" : `part ${values.shard} of ${named.length} is empty`;
    throw new Error(`nothing asked: there were no programs, ${why}`);
  }
  const { force } = values;

  const tree = new Tree();
  const spec = await toolchain(tree);
  // What the engine and the LIR evaluator answer depends on the program, the libraries it can load and the binary: of one
  // built from this tree on the crates they are made of, which no printer is; of any other on every byte.
  const compiler =
    spec === binaryPath(tree.compiler())
      ? tree.hash(compilerWithout([...Object.values(PRINTERS), ...APART]))
      : new Bun.CryptoHasher("sha256").update(readFileSync(spec)).digest("hex");
  const sourceKey = (p: Program) => tree.hash([`${p.path}/**`, "libs/*/*.slg"], [compiler, "--digests", ...STRICT]);

  const times = new Times();
  const pool = new Pool(jobs);
  const costs: Costs = existsSync(COSTS) ? (JSON.parse(readFileSync(COSTS, "utf8")) as Costs) : {};
  const lastTime = (side: string, program: string) => costs[side]?.[program];
  const ask = (side: string, p: Program, args: string[]) =>
    pool.run(lastTime(side, p.name) ?? Number.POSITIVE_INFINITY, async () => {
      const ran = await capture([spec, ...args]);
      times.add(side, "run", ran.cost, p.name);
      return ran;
    });

  const engines = new Map(
    wanted.map((p) => [
      p.name,
      remembered(
        "engine",
        sourceKey(p),
        force,
        () => ask("engine", p, ["test", p.path, "--json", "--digests", ...STRICT]),
        (r) => (replyOf(r.out)?.result.checks?.length ?? 0) > 0,
      ).then(({ out, err, busy }) => {
        if (busy) return { checks: undefined, red: lastLines(err, 15) };
        const reply = replyOf(out);
        const checks: Checks = reply ? engineChecks(reply) : new Map();
        const stopped = reply ? stoppedBy(reply, p.warns).map((d) => `${d.severity}[${d.code}] ${d.message}`) : [];
        if (reply?.result.checks)
          stopped.push(
            ...warnsOfNothing(
              p.warns,
              reply.diagnostics.map((d) => d.code),
            ),
          );
        if (stopped.length === 0 && checks.size === 0) stopped.push("no check ran", ...lastLines(err || out, 15));
        if (checks.size > 0 && runs(checks) === 0) stopped.push("every check is blocked, so no side is compared with another");
        return { checks, red: stopped.length > 0 ? stopped : unexpected(checks, p.expected) };
      }),
    ]),
  );
  const engineOf = async (p: Program): Promise<Engine> => (await engines.get(p.name))?.checks;
  /** How many checks of a program can run: with one draw, for one tenth of what all of them take. */
  const countOf = async (p: Program): Promise<number> => {
    const args = ["test", p.path, "--json", "--no-mends", "--runs", "1", "--traces", "1", "--steps", "1"];
    const { out } = await remembered(
      "count",
      sourceKey(p),
      force,
      () => ask("count", p, args),
      (r) => replyOf(r.out) !== undefined,
    );
    const reply = replyOf(out);
    return reply ? runs(engineChecks(reply)) : 0;
  };

  const lir = async (p: Program): Promise<[string, Side]> => {
    const command = ["lir", p.path, "--eval", "--json", "--digests"];
    const answer = await remembered(
      "lir",
      sourceKey(p),
      force,
      () => ask("lir", p, command),
      (r) => sideChecks(r.out).size > 0,
    );
    if (answer.busy) return [p.name, unjudged("lir", lastLines(answer.err, 15))];
    const checks = sideChecks(answer.out);
    const code = p.refused.get("lir");
    const refusal = checks.size === 0 ? { codes: codesOf(answer.out), why: answer.err || answer.out } : undefined;
    if (code !== undefined) return [p.name, { name: "lir", problems: refusalProblems(code, refusal), outcome: "refused" }];
    if (refusal) return [p.name, { name: "lir", problems: ["does not lower", ...lastLines(refusal.why, 15)], outcome: "ran" }];
    return [p.name, against(await engineOf(p), checks, "lir", answer.known ? "known" : "ran")];
  };

  const run = {
    spec,
    work: WORK,
    force,
    pool,
    slots: jobs,
    times,
    warnings: true,
    sanitized: false,
    counts: [],
    lastTime,
    engine: engineOf,
  };
  /** A target whose tools do not run is not judged, and says so of each program; the others are. */
  const side = async (t: string): Promise<Map<string, Side>> => {
    const versions = await versionsOf(t === MIXED ? MIXED_TOOLS : (TARGETS[t] ?? [])).catch((e: Error) => e);
    if (typeof versions === "string") return t === MIXED ? judgeMixed(run, wanted, versions) : judgeTarget(run, t, wanted, versions);
    const its = t === MIXED ? wanted.filter((p) => p.kills !== undefined) : wanted;
    return new Map(its.map((p) => [p.name, unjudged(t, [versions.message])]));
  };
  const sides = await Promise.all([Promise.all(wanted.map(lir)).then((rows) => new Map(rows)), ...targets.map(side)]);
  const verdicts: Verdict[] = [];
  for (const p of wanted) {
    const { checks, red } = (await engines.get(p.name)) ?? { checks: undefined, red: [] };
    verdicts.push({ program: p, engine: checks, red, sides: sides.flatMap((s) => s.get(p.name) ?? []) });
  }

  const names = ["lir", ...targets];
  for (const side of ["engine", ...names]) costs[side] = { ...costs[side], ...Object.fromEntries(times.runs(side)) };
  keep(COSTS, JSON.stringify(costs));
  const lines = values.fix ? overtaken(verdicts) : [];
  if (lines.length > 0) {
    await takeOut(lines);
    console.log(`no longer refused, and judged now: ${lines.map((l) => `${l.program} on ${l.side}`).join(", ")}`);
    const freed = [...new Set(lines.map((l) => l.program))];
    const again = [process.execPath, import.meta.path, ...freed, ...targets.flatMap((t) => ["--target", t]), "--jobs", String(jobs)];
    return Bun.spawnSync(again, { stdio: ["ignore", "inherit", "inherit"] }).exitCode ?? 1;
  }
  if (values.table) console.log(table(verdicts));
  console.log(report(verdicts, names));
  const isIndexed = heldIndex(verdicts, values.index ?? false);
  asked(wanted.length, "programs", named.length);
  // A part has compared its own checks. How many the others have to compare says a run with one draw:
  // it misses the few that need more draws to meet their case, two of 5,114 on 2026-12-25.
  const others = named.filter((p) => !wanted.includes(p));
  const there = await Promise.all(others.map(async (p) => ({ p, checks: await countOf(p) })));
  for (const name of names.filter((n) => n !== MIXED)) {
    const here = verdicts.reduce((n, v) => n + (v.sides.find((s) => s.name === name)?.compared ?? 0), 0);
    const elsewhere = there.filter(({ p }) => !p.refused.has(name)).reduce((n, { checks }) => n + checks, 0);
    asked(here, `checks compared on ${name}`, here + elsewhere);
  }
  if (values.times) console.log(`\n${times.report(["engine", ...names], (performance.now() - began) / 1000)}`);
  return isIndexed && verdicts.every((v) => v.red.length === 0 && v.sides.every((s) => s.problems.length === 0)) ? 0 : 1;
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
    console.error(`src/bin/corpus: ${error.message}`);
    process.exit(error.code?.startsWith("ERR_PARSE_ARGS") ? 2 : 1);
  }
}
