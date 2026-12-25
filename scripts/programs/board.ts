// How far each example program of the design gets in the toolchain, as the documents have it: the measure of what is
// left to build. A program that is green stays so: scripts/programs/green.txt names them, and only grows.
// Usage: bin/programs --help
import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import { parseArgs } from "node:util";
import { replyOf } from "../corpus/reply.ts";
import { Tree } from "../gate/inputs.ts";
import { toolchain } from "../gate/toolchain.ts";
import { asked } from "../lib/asked.ts";
import { ROOT } from "../lib/files.ts";
import { anchor } from "../lib/markdown.ts";

const TOURS = ["docs/idea/24-examples.md", "docs/idea/15-domain-tour.md"];
const POCS = "docs/pocs/*/program.md";
const FLOOR = "scripts/programs/green.txt";

/** Whether a document is one of those whose programs are run here. */
export const isLarger = (path: string): boolean => TOURS.includes(path) || new Bun.Glob(POCS).match(path);
const WORK = join(ROOT, "tmp/programs");

/** Seconds a program may take. Only a hang needs that many, also on a machine that is busy with something else. */
export const LIMIT = 300;
export const NO_ANSWER = `the tool gave no whole answer, or took more than ${LIMIT} s`;

/** A check that passed and had nothing to ask: no call of a traced rule was accepted, no left side ever held. */
const VACUOUS = "E-VACUOUS";

const HELP = `Usage: bin/programs [name]... [--floor] [--add]

Runs each larger program of the docs, as its document has it, through \`spec-lang test\`, and says how far it gets:
its name, the stage it reached (parse, check, test, vacuous, untrue, green), the checks that passed, and the codes that stopped
it. A program whose checks all pass and one of which asked nothing (${VACUOUS}) is vacuous and not green.
One of which the document says \`Without the line \`x\`, \`a_law\` is false\` is tried without it, and is untrue when that
check does not fail.
With names: only those, each with the first thing that stopped it.

  --floor    exit 1 when a program that ${FLOOR} names is not green any more
  --add      write the green ones that it does not name into it; it never takes one out
  --help     this text

The binary is the one in SPEC_LANG, or else what bin/toolchain builds.`;

/** What a document says of a program of its own: with that line taken out, that check fails. */
export type Without = { line: string; check: string };

/** A program of a document: its files by their path, and which of its lines the document says are missed. */
export type Example = { name: string; from: string; files: Map<string, string>; without: Without[] };

/** A file name is a module name: one that no library has, or `use web;` in `web.slg` would use itself. */
const ALONE = "example.slg";

/** `// postly/orgs.slg: who may speak`, on the first line of a fence: the file that it is, beside the others of its heading. */
const FILE = /^\/\/ ((?:\w+\/)*\w+\.slg)\b/;

/** `Without the line `lease = none;`, `one_at_a_time` is false`: a sentence that the board tries. */
const MISSED = /\bWithout the line `([^`]+)`, `(\w+)` is false\b/g;

/** The programs of a document that holds many, each named by the heading its `slg` fences are under. */
export function sections(text: string, from: string): Example[] {
  const found: Example[] = [];
  let title = "";
  let source: string[] | undefined;
  text.split("\n").forEach((line, i) => {
    if (source) {
      if (line === "```") {
        put(found, { name: title, from }, source);
        source = undefined;
      } else source.push(line);
    } else if (line === "```slg") {
      // Blank lines before it keep a diagnostic's line the document's.
      source = Array<string>(i + 1).fill("");
    } else if (line.startsWith("## ")) title = anchor((line.slice(3).split(":")[0] as string).trim());
    else {
      const missed = [...line.matchAll(MISSED)].map(([, line = "", check = ""]) => ({ line, check }));
      if (missed.length && found.at(-1)?.name !== title) throw new Error(`${from}:${i + 1}: no program stands above this line`);
      found.at(-1)?.without.push(...missed);
    }
  });
  return found;
}

function put(found: Example[], of: Pick<Example, "name" | "from">, source: string[]): void {
  const path = FILE.exec(source.find((l) => l) ?? "")?.[1] ?? ALONE;
  const last = found.at(-1);
  const files = last?.name === of.name ? last.files : new Map<string, string>();
  if (files.has(path)) throw new Error(`${of.from}: two programs are named ${of.name}`);
  if (last?.files !== files) found.push({ ...of, files, without: [] });
  files.set(path, source.join("\n"));
}

export type Result = {
  stage: string;
  passed: number;
  checks: number;
  /** Codes with how often each came, most frequent first. */
  codes: [string, number][];
  first?: string;
};

/** What `spec-lang test --json` said: the last stage it reached, and what stopped it there. */
export function read(output: string): Result {
  const reply = replyOf(output);
  if (!reply) return { stage: "crashed", passed: 0, checks: 0, codes: [], first: NO_ANSWER };
  const { stage, checks = [], counts } = reply.result;
  const problems = reply.diagnostics.filter((d) => d.severity !== "warning" || d.code === VACUOUS);
  const count = new Map<string, number>();
  for (const { code } of problems) count.set(code, (count.get(code) ?? 0) + 1);
  const [one] = problems;
  const passed = counts?.passed ?? 0;
  const pass = count.has(VACUOUS) ? "vacuous" : "green";
  return {
    stage: stage === "test" && passed === checks.length ? pass : stage,
    passed,
    checks: checks.length,
    codes: [...count].sort(([, a], [, b]) => b - a),
    ...(one && { first: `${one.span ? `line ${one.span.start.line}: ` : ""}${one.message}` }),
  };
}

function examples(): Example[] {
  const text = (path: string) => readFileSync(join(ROOT, path), "utf8");
  const tours = TOURS.flatMap((path) => sections(text(path), path));
  const pocs = [...new Bun.Glob(POCS).scanSync(ROOT)]
    .sort()
    .flatMap((path) => sections(text(path), path).map((e) => ({ ...e, name: basename(dirname(path)) })));
  const all = [...tours, ...pocs];
  const twice = all.find((e, i) => all.findIndex((o) => o.name === e.name) !== i);
  if (twice) throw new Error(`two programs are named ${twice.name}`);
  return all;
}

async function test(binary: string, name: string, files: Map<string, string>): Promise<string> {
  const dir = join(WORK, name);
  rmSync(dir, { recursive: true, force: true });
  for (const [path, source] of files) {
    mkdirSync(dirname(join(dir, path)), { recursive: true });
    writeFileSync(join(dir, path), source);
  }
  const child = Bun.spawn(["timeout", `${LIMIT}`, binary, "test", dir, "--json"], { stdout: "pipe", stderr: "ignore" });
  return new Response(child.stdout).text();
}

/** The program without the one line that has this text: an empty one stands for it, so every other keeps its number. */
export function lacking(files: Map<string, string>, line: string): Map<string, string> {
  const lines = [...files.values()].flatMap((source) => source.split("\n")).filter((l) => l.includes(line));
  if (lines.length !== 1) throw new Error(`${lines.length} lines have \`${line}\`: one has to`);
  return new Map([...files].map(([path, source]) => [path, source.replace(lines[0] as string, "")]));
}

/** A green program is held to what its document says of it. */
async function run(binary: string, { name, files, without }: Example): Promise<Result> {
  const result = read(await test(binary, name, files));
  if (result.stage !== "green") return result;
  for (const [i, { line, check }] of without.entries()) {
    const reply = replyOf(await test(binary, `${name}.without-${i + 1}`, lacking(files, line)));
    const failed = reply?.result.checks?.filter((c) => c.status === "fail").map((c) => c.check) ?? [];
    if (!failed.some((c) => c === check || c.endsWith(`.${check}`)))
      return {
        ...result,
        stage: "untrue",
        first: `without \`${line}\` \`${check}\` does not fail; ${failed.join(", ") || "nothing"} does`,
      };
  }
  return result;
}

function row(e: Example, r: Result): string {
  const cells = [e.name.padEnd(32), r.stage.padEnd(8), (r.checks ? `${r.passed}/${r.checks}` : "-").padEnd(8)];
  return [...cells, r.codes.map(([code, n]) => (n > 1 ? `${code} x${n}` : code)).join(", ")].join(" ").trimEnd();
}

/** What the list of green programs says against a run of `ran`: those it lost, those it does not name yet, and the list
 * with them, in the order of the documents. A name that no document has any more is lost: whoever renames one says so. */
export function compare(kept: string[], green: string[], all: string[], ran: string[]) {
  const lost = kept.filter((n) => !green.includes(n) && (ran.includes(n) || !all.includes(n)));
  const won = green.filter((n) => !kept.includes(n));
  const gone = kept.filter((n) => !all.includes(n));
  return { lost, won, names: [...all.filter((n) => kept.includes(n) || won.includes(n)), ...gone] };
}

async function main(args: string[]): Promise<number> {
  const { values, positionals: names } = parseArgs({
    args,
    allowPositionals: true,
    options: {
      help: { type: "boolean", short: "h" },
      floor: { type: "boolean", default: false },
      add: { type: "boolean", default: false },
    },
  });
  if (values.help) {
    console.log(HELP);
    return 0;
  }
  const all = examples();
  const unknown = names.find((n) => !all.some((e) => e.name === n));
  if (unknown) {
    console.error(`bin/programs: no program ${unknown}; there are: ${all.map((e) => e.name).join(" ")}`);
    return 2;
  }
  const chosen = names.length ? all.filter((e) => names.includes(e.name)) : all;
  const binary = await toolchain(new Tree());
  const results = await Promise.all(chosen.map(async (e) => ({ e, r: await run(binary, e) })));
  for (const { e, r } of results) {
    console.log(row(e, r));
    if (names.length && r.first) console.log(`  ${e.from}: ${r.first}`);
  }
  asked(chosen.length, "example programs");
  const green = results.filter(({ r }) => r.stage === "green").map(({ e }) => e.name);
  console.log(`\n${green.length} of ${chosen.length} green`);
  const file = join(ROOT, FLOOR);
  const kept = readFileSync(file, "utf8").split("\n").filter(Boolean);
  if (values.floor && kept.length === 0) throw new Error(`${FLOOR} names no program: there is no floor`);
  const {
    lost,
    won,
    names: grown,
  } = compare(
    kept,
    green,
    all.map((e) => e.name),
    chosen.map((e) => e.name),
  );
  if (won.length && values.add) writeFileSync(file, `${grown.join("\n")}\n`);
  if (won.length) console.log(values.add ? `added to ${FLOOR}: ${won.join(" ")}` : `green and not in ${FLOOR}: ${won.join(" ")} (--add)`);
  if (!values.floor || !lost.length) return 0;
  console.error(`no longer green: ${lost.join(" ")}`);
  return 1;
}

if (import.meta.main) {
  try {
    process.exit(await main(process.argv.slice(2)));
  } catch (e) {
    console.error(`bin/programs: ${(e as Error).message}`);
    process.exit(1);
  }
}
