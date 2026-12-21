// The judge of the compiler (docs/decisions/009-one-compiler-any-language.md): for every program of the corpus, the
// status of every check must be the same from the engine, the LIR evaluator and each printer's output.
// Usage: src/bin/corpus --help
//
// What a printed program reports is a function of its files and of the target's toolchain, so a result is kept under
// the hash of both (tmp/corpus/results/) and an unchanged program is not built again.
import { copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, renameSync, rmSync, statSync, writeFileSync } from "node:fs";
import { availableParallelism } from "node:os";
import { dirname, join, relative } from "node:path";
import { parseArgs } from "node:util";
import { Tree } from "../gate/inputs.ts";
import { toolchain } from "../gate/toolchain.ts";
import { ROOT } from "../lib/files.ts";
import { type Checks, differences, engineChecks, sideChecks } from "./judge.ts";

/** One printer per name, with the commands whose versions decide what its output does. */
const TARGETS: Record<string, string[][]> = {
  rust: [["rustc", "-vV"]],
  ts: [["bun", "--revision"]],
  ruby: [["ruby", "-v"]],
  cpp: [
    ["c++", "--version"],
    ["cmake", "--version"],
  ],
};

const HELP = `Usage: src/bin/corpus [program]... [--target ${Object.keys(TARGETS).join("|")}]... [--table] [--force] [--jobs N]

Runs every check of every program on the engine, the LIR evaluator and each target's printed code, and compares them.
A program is a directory of src/corpus/, or todo-app / platformer for the POCs; none named: all of them.

  --target T   judge only this printer (repeatable; default: all)
  --table      one row per program, also when everything agrees
  --force      build and run printed code whose result is already known
  --jobs N     programs at once (default: half the cores; every build is parallel itself)

SPEC_LANG=<binary> judges that binary. Exit 0 when all agree and the engine is green, 1 otherwise, 2 on usage.`;

const WORK = join(ROOT, "tmp/corpus");
/** One command may take this long; a printed loop that does not end is a disagreement, not a hung gate. */
const LIMIT_MS = 10 * 60_000;
/** Every printed C++ project carries the same runtime: with ccache it is compiled once, not once per program. */
const shareObjects: Record<string, string> = Bun.which("ccache")
  ? { CMAKE_CXX_COMPILER_LAUNCHER: "ccache", CCACHE_BASEDIR: join(WORK, "projects"), CCACHE_NOHASHDIR: "1" }
  : {};
/** Directories a printed project builds into; they are not part of what was printed. */
const BUILD_OUTPUT = new Set(["target", "build", "node_modules", "dist", ".bundle", "vendor"]);

type Program = { name: string; path: string; flags: string[] };
type Side = { name: string; problems: string[]; cached: boolean };
type Verdict = { program: Program; engine: Checks; red: string[]; sides: Side[] };

function programs(): Program[] {
  const corpus = readdirSync(join(ROOT, "src/corpus"), { withFileTypes: true }).filter((d) => d.isDirectory());
  return [
    ...corpus.map((d) => ({ name: d.name, path: `src/corpus/${d.name}`, flags: ["--deny", "warnings"] })),
    ...["todo-app", "platformer"].map((name) => ({ name, path: `pocs/${name}/src`, flags: [] })),
  ].sort((a, b) => (a.name < b.name ? -1 : 1));
}

type Ran = { code: number; out: string; err: string };

async function capture(command: string[], env: Record<string, string> = {}): Promise<Ran> {
  const child = Bun.spawn(command, {
    cwd: ROOT,
    env: { ...process.env, ...env },
    timeout: LIMIT_MS,
    stdin: "ignore",
    stdout: "pipe",
    stderr: "pipe",
  });
  const [out, err] = await Promise.all([new Response(child.stdout).text(), new Response(child.stderr).text()]);
  return { code: await child.exited, out, err };
}

function keep(path: string, text: string): void {
  mkdirSync(dirname(path), { recursive: true });
  const partial = `${path}.${process.pid}`;
  writeFileSync(partial, text);
  renameSync(partial, path);
}

const lastLines = (text: string, n: number): string[] => text.trimEnd().split("\n").slice(-n);

function printedFiles(dir: string, base = dir): string[] {
  return readdirSync(dir, { withFileTypes: true }).flatMap((e) => {
    if (e.isDirectory()) return BUILD_OUTPUT.has(e.name) ? [] : printedFiles(join(dir, e.name), base);
    return [relative(base, join(dir, e.name))];
  });
}

/** Make `to` hold what `from` holds, touching only files that differ, so the target's own build stays incremental. */
function sync(from: string, to: string): void {
  const fresh = new Set(printedFiles(from));
  if (existsSync(to)) for (const f of printedFiles(to)) if (!fresh.has(f)) rmSync(join(to, f));
  for (const f of fresh) {
    const a = join(from, f);
    const b = join(to, f);
    if (existsSync(b) && readFileSync(a).equals(readFileSync(b)) && statSync(a).mode === statSync(b).mode) continue;
    mkdirSync(dirname(b), { recursive: true });
    copyFileSync(a, b);
  }
}

function treeHash(dir: string, salt: string): string {
  const h = new Bun.CryptoHasher("sha256").update(salt);
  for (const f of printedFiles(dir).sort()) h.update(`\0${f}\0`).update(readFileSync(join(dir, f)));
  return h.digest("hex").slice(0, 24);
}

async function judgeTarget(spec: string, p: Program, target: string, salt: string, engine: Checks, force: boolean): Promise<Side> {
  const project = join(WORK, "projects", target, p.name);
  const printed = `${project}.printed`;
  rmSync(printed, { recursive: true, force: true });
  const build = await capture([spec, "build", p.path, "--target", target, "--tests", "--out", printed]);
  if (build.code !== 0) return { name: target, problems: ["does not print", ...lastLines(build.err, 15)], cached: false };
  const kept = join(WORK, "results", target, `${treeHash(printed, salt)}.jsonl`);
  const cached = !force && existsSync(kept);
  if (!cached) {
    sync(printed, project);
    const run = await capture([join(project, "bin/test")], shareObjects);
    const answered = sideChecks(run.out);
    if (answered.size === 0) return { name: target, problems: ["does not build or run", ...lastLines(run.err || run.out, 25)], cached };
    // A runner that died half way has answered nothing worth remembering.
    if ([...engine.keys()].some((name) => !answered.has(name)))
      return { name: target, problems: differences(engine, answered, target), cached };
    keep(kept, run.out);
  }
  rmSync(printed, { recursive: true, force: true });
  return { name: target, problems: differences(engine, sideChecks(readFileSync(kept, "utf8")), target), cached };
}

/** Run a command whose output depends only on `key`, or read what it printed last time. Only a usable output is kept. */
async function remembered(
  side: string,
  key: string,
  command: string[],
  usable: (r: Ran) => boolean,
  force: boolean,
): Promise<Ran & { cached: boolean }> {
  const kept = join(WORK, "results", side, `${key}.jsonl`);
  if (!force && existsSync(kept)) return { code: 0, out: readFileSync(kept, "utf8"), err: "", cached: true };
  const ran = await capture(command);
  if (usable(ran)) keep(kept, ran.out);
  return { ...ran, cached: false };
}

async function judge(spec: string, p: Program, source: string, targets: Map<string, string>, force: boolean): Promise<Verdict> {
  const [test, lir] = await Promise.all([
    remembered("engine", source, [spec, "test", p.path, "--json", ...p.flags], (r) => r.code === 0, force),
    remembered("lir", source, [spec, "lir", p.path, "--eval", "--json"], (r) => sideChecks(r.out).size > 0, force),
  ]);
  const engine = engineChecks(test.out);
  let red: string[] = [];
  if (test.code !== 0 || engine.size === 0) {
    const shown = await capture([spec, "test", p.path, ...p.flags]);
    red = `${shown.out}${shown.err}`
      .split("\n")
      .filter((l) => !/^ {4}pass /.test(l))
      .slice(0, 30);
  }
  const lirChecks = sideChecks(lir.out);
  const lirSide: Side = {
    name: "lir",
    problems: lirChecks.size === 0 ? ["does not lower", ...lastLines(lir.err, 15)] : differences(engine, lirChecks, "lir"),
    cached: lir.cached,
  };
  const printed = await Promise.all([...targets].map(([t, salt]) => judgeTarget(spec, p, t, salt, engine, force)));
  return { program: p, engine, red, sides: [lirSide, ...printed] };
}

function count(engine: Checks): string {
  const n = { pass: 0, fail: 0, blocked: 0 };
  for (const s of engine.values()) n[s]++;
  return [`${n.pass} pass`, n.blocked ? `${n.blocked} blocked` : "", n.fail ? `${n.fail} FAIL` : ""].filter(Boolean).join(", ");
}

async function main(): Promise<number> {
  const { values, positionals } = parseArgs({
    allowPositionals: true,
    options: {
      help: { type: "boolean", short: "h" },
      target: { type: "string", multiple: true, default: Object.keys(TARGETS) },
      table: { type: "boolean" },
      force: { type: "boolean", default: false },
      jobs: { type: "string", default: String(Math.max(1, Math.floor(availableParallelism() / 2))) },
    },
  });
  if (values.help) {
    console.log(HELP);
    return 0;
  }
  const all = programs();
  const unknown = [
    ...positionals.filter((n) => !all.some((p) => p.name === n)).map((n) => `no program ${n}`),
    ...values.target.filter((t) => !(t in TARGETS)).map((t) => `no target ${t}`),
  ];
  const jobs = Number(values.jobs);
  if (!Number.isInteger(jobs) || jobs < 1) unknown.push(`--jobs ${values.jobs}`);
  if (unknown.length > 0) {
    console.error(`src/bin/corpus: ${unknown.join("; ")}`);
    return 2;
  }

  const tree = new Tree();
  const spec = toolchain(tree);
  // What the engine and the LIR evaluator answer depends on the binary, the program and the libraries it can load.
  const compiler = process.env.SPEC_LANG ? new Bun.CryptoHasher("sha256").update(readFileSync(spec)).digest("hex") : tree.compiler();
  const sourceKey = (p: Program) => tree.hash([`${p.path}/**`, "libs/*/*.slg"], [compiler, ...p.flags]);
  const targets = new Map<string, string>();
  for (const t of values.target) {
    const versions = await Promise.all((TARGETS[t] as string[][]).map((c) => capture(c)));
    const missing = versions.findIndex((v) => v.code !== 0);
    if (missing >= 0) throw new Error(`${t}: \`${TARGETS[t]?.[missing]?.join(" ")}\` does not run`);
    targets.set(t, versions.map((v) => v.out).join("\n"));
  }

  const wanted = positionals.length > 0 ? all.filter((p) => positionals.includes(p.name)) : all;
  const queue = [...wanted];
  const verdicts: Verdict[] = [];
  const worker = async () => {
    for (let p = queue.shift(); p !== undefined; p = queue.shift())
      verdicts.push(await judge(spec, p, sourceKey(p), targets, values.force));
  };
  await Promise.all(Array.from({ length: Math.min(jobs, wanted.length) }, worker));
  verdicts.sort((a, b) => (a.program.name < b.program.name ? -1 : 1));

  if (values.table) {
    const width = Math.max(...verdicts.map((v) => v.program.name.length));
    for (const v of verdicts) {
      const cells = v.sides.map((s) => `${s.name} ${s.problems.length === 0 ? "agrees" : "DISAGREES"}`);
      console.log(`${v.program.name.padEnd(width)}  ${(v.red.length > 0 ? "RED" : count(v.engine)).padEnd(20)}  ${cells.join("  ")}`);
    }
  }
  let bad = 0;
  for (const v of verdicts) {
    if (v.red.length > 0) console.log(`\n${v.program.name}: the engine is not green\n${v.red.map((l) => `  ${l}`).join("\n")}`);
    for (const s of v.sides) {
      if (s.problems.length === 0) continue;
      const shown = s.problems.slice(0, 26);
      if (s.problems.length > shown.length) shown.push(`and ${s.problems.length - shown.length} more`);
      console.log(`\n${v.program.name}, ${s.name}:\n${shown.map((l) => `  ${l}`).join("\n")}`);
    }
    if (v.red.length > 0 || v.sides.some((s) => s.problems.length > 0)) bad++;
  }
  const checks = verdicts.reduce((n, v) => n + v.engine.size, 0);
  console.log(`engine: green on ${verdicts.filter((v) => v.red.length === 0).length} of ${verdicts.length} programs, ${checks} checks`);
  for (const name of ["lir", ...targets.keys()]) {
    const sides = verdicts.flatMap((v) => v.sides.filter((s) => s.name === name));
    const known = sides.filter((s) => s.cached).length;
    console.log(
      `${name}: agrees on ${sides.filter((s) => s.problems.length === 0).length} of ${sides.length}${known ? ` (${known} unchanged)` : ""}`,
    );
  }
  return bad > 0 ? 1 : 0;
}

if (import.meta.main) {
  try {
    process.exit(await main());
  } catch (e) {
    const error = e as Error & { code?: string };
    console.error(`src/bin/corpus: ${error.message}`);
    process.exit(error.code?.startsWith("ERR_PARSE_ARGS") ? 2 : 1);
  }
}
