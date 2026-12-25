// Whether the same question gets the same answer: of two binaries of the toolchain, or of one that is asked twice, in two
// processes and with different numbers of threads. Replies are compared byte for byte, on every program of the corpus,
// every POC and every program of golden/, whose checks are red. A change that makes the interpreter faster shows with it
// that it changed nothing else.
// Usage: src/bin/same --help.
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { availableParallelism } from "node:os";
import { dirname, join, resolve } from "node:path";
import { parseArgs } from "node:util";
import { Tree } from "../gate/inputs.ts";
import { PRINTERS } from "../gate/sources.ts";
import { toolchain } from "../gate/toolchain.ts";
import { ROOT, treeFiles } from "../lib/files.ts";
import { Pool } from "./pool.ts";
import { BUILD_LIMITS, capture, endAll, RUN_LIMITS } from "./process.ts";
import { type Program, programs } from "./programs.ts";
import {
  asked,
  type Beside,
  calls,
  changed,
  type Decl,
  declares,
  LEFT_OUT,
  type Question,
  questions,
  tested,
  theEnd,
  written,
} from "./verbs.ts";

const HELP = `Usage: src/bin/same <binary>|itself [program]... [--verbs] [--threads N]... [--full] [--shard I/N] [--jobs N]

Asks <binary>, one built before a change, and the toolchain as it is now to test every program, and compares what they
say byte for byte. \`itself\`: the one of now is asked both times. A program is the end of a path: \`sheet/src\`,
\`corpus/f02-sums\`.

  --verbs      ask every other verb too, none of which changes a program, and print it in every language
  --threads N  how many threads the second one uses for a program (repeatable; default: 1 and 4; with \`itself\`: 4)
  --full       \`test\` samples as much as it does; else a fifth of it, which takes about a minute on eight cores
  --shard I/N  every N-th program, from the I-th
  --jobs N     programs at once (default: every core)

SPEC_LANG=<binary> is the one of now. What another <binary> said is kept in tmp/same. Exit 0 when nothing differs and
every question got an answer; those that take too long are left out by name (LEFT_OUT in scripts/corpus/verbs.ts).`;

/** No place to keep a result in: from what the first process kept the second would only repeat it. */
const ALONE = { SPEC_LANG_CACHE: "", XDG_CACHE_HOME: "", HOME: "" };

/** The directories that hold a program of golden/: every one with a source and no directory of the same program above. */
export function golden(files: string[]): string[] {
  const dirs = files.map((f) => /^(src\/golden\/[^/]+\/[^/]+)\/.*\.slg$/.exec(f)?.[1]).filter((d) => d !== undefined);
  return [...new Set(dirs)].sort();
}

/** Where two texts part, with what stands around it. */
export function parting(a: string, b: string): string {
  let i = 0;
  while (i < Math.min(a.length, b.length) && a[i] === b[i]) i++;
  const around = (s: string) => s.slice(Math.max(0, i - 60), i + 100).replaceAll("\n", "\\n");
  return `  was  ..${around(a)}..\n  now  ..${around(b)}..`;
}

/** The I-th of N, from the first. */
export function shard<T>(all: T[], part: string | undefined): T[] {
  if (part === undefined) return all;
  const [i = 0, n = 0] = part.split("/").map(Number);
  if (!(Number.isInteger(i) && Number.isInteger(n) && 1 <= i && i <= n)) throw new Error(`--shard ${part}: not I/N`);
  return all.filter((_, at) => at % n === i - 1);
}

/** The whole reply; `undefined` when there was none in time. */
async function said(binary: string, { args, threads, end }: Question, on: number): Promise<string | undefined> {
  const ran = await capture([binary, ...args, ...(threads ? ["--jobs", String(on)] : [])], RUN_LIMITS, ALONE);
  return ran.ended ? undefined : `exit ${ran.code}\n${end ? theEnd(ran.out) : ran.out}${ran.err}`;
}

/** One asked first, on one thread, and the one of now after it. */
class Asked {
  replies = 0;
  differ = 0;
  late = 0;

  constructor(
    private readonly before: string,
    private readonly now: string,
    private readonly threads: number[],
    private readonly kept: string | undefined,
  ) {}

  /** What the first one said. Where they part is printed. */
  async ask(question: Question, of: string): Promise<string | undefined> {
    const was = await this.first(question, of);
    for (const on of question.threads ? this.threads : this.threads.slice(0, 1)) {
      const is = was === undefined ? undefined : await said(this.now, question, on);
      if (is === undefined || was === undefined) {
        this.late++;
        console.log(`${question.args.join(" ")}, ${on} thread(s): no answer in ${RUN_LIMITS.cpu} s of processor time`);
        continue;
      }
      this.replies++;
      if (is === was) continue;
      this.differ++;
      console.log(`${question.args.join(" ")}, ${on} thread(s): another answer\n${parting(was, is)}`);
    }
    return was;
  }

  private async first(question: Question, of: string): Promise<string | undefined> {
    if (this.kept === undefined) return await said(this.before, question, 1);
    const [text, file] = [Bun.hash(of).toString(16), join(this.kept, Bun.hash(question.args.join(" ")).toString(16))];
    if (existsSync(file)) {
      const [known, ...reply] = readFileSync(file, "utf8").split("\n");
      if (known === text) return reply.join("\n");
    }
    const reply = await said(this.before, question, 1);
    if (reply === undefined) return undefined;
    mkdirSync(this.kept, { recursive: true });
    writeFileSync(file, `${text}\n${reply}`);
    return reply;
  }
}

/** The result in a reply to `--json`, as far as it has one. */
function result(reply: string | undefined): { decls?: Decl[]; holes?: { name: string }[]; source?: string } {
  const line = reply?.split("\n")[1] ?? "";
  return (line.startsWith("{") ? JSON.parse(line).result : undefined) ?? {};
}

/**
 * What some verbs need beside a program ([`Beside`]), in tmp/same/beside. A program finds the libraries of its proof of
 * concept beside its directory, so both have to go along.
 */
function beside(program: string, files: string[], decls: Decl[]): Beside {
  const own = files.filter((f) => f.startsWith(`${program}/`) && f.endsWith(".slg"));
  const texts = own.map((f) => ({ f, text: readFileSync(join(ROOT, f), "utf8") }));
  const at = texts.findIndex(({ text }) => changed(text) !== undefined);
  const to = `tmp/same/beside/${program.replaceAll("/", "_")}`;
  const libs = files.filter((f) => f.startsWith(`${dirname(program)}/libs/`) && f.endsWith(".slg") && program.startsWith("pocs/"));
  const write = (dir: string, source: string, text = readFileSync(join(ROOT, source), "utf8")) => {
    const file = join(ROOT, dir, source);
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(file, text);
  };
  rmSync(join(ROOT, to), { recursive: true, force: true });
  const out: Beside = {};
  const log = calls(decls);
  if (log !== undefined) {
    write(to, "calls.jsonl", log);
    out.log = `${to}/calls.jsonl`;
  }
  if (at < 0) return out;
  for (const dir of [`${to}/changed`, `${to}/repository`]) for (const f of libs) write(dir, f);
  for (const { f, text } of texts) write(`${to}/repository`, f, text);
  commit(join(ROOT, to, "repository"));
  for (const [i, { f, text }] of texts.entries()) {
    for (const dir of ["changed", "repository"]) write(`${to}/${dir}`, f, i === at ? changed(text) : text);
  }
  return { ...out, changed: `${to}/changed/${program}`, repository: `${to}/repository/${program}` };
}

/** Makes `dir` a repository of git with all that is in it as its one commit, by nobody and at no time. */
function commit(dir: string): void {
  const nobody = { NAME: "nobody", EMAIL: "nobody", DATE: "2000-01-01T00:00:00Z" };
  const by = Object.entries(nobody).flatMap(([key, v]) => [`GIT_AUTHOR_${key}`, `GIT_COMMITTER_${key}`].map((name) => [name, v]));
  const env = { PATH: process.env.PATH, GIT_CONFIG_GLOBAL: "/dev/null", GIT_CONFIG_NOSYSTEM: "1", ...Object.fromEntries(by) };
  for (const args of [
    ["init", "-q"],
    ["add", "-A"],
    ["commit", "-q", "-m", "as it was"],
  ]) {
    const { exitCode, stderr } = Bun.spawnSync(["git", ...args], { cwd: dir, env });
    if (exitCode !== 0) throw new Error(`git ${args[0]} in ${dir}: ${stderr}`);
  }
}

/** Whether both print the same files of these programs, in every language. Those that have none are left out. */
async function printed(before: string, now: string, programs: Program[]): Promise<string[]> {
  const dirs = ["was", "now"].map((side) => join(ROOT, "tmp/same/printed", side));
  for (const [i, dir] of dirs.entries()) {
    rmSync(dir, { recursive: true, force: true });
    mkdirSync(dir, { recursive: true });
    const named = programs.map((p) => `${p.name}=${p.path}`);
    const command = [i === 0 ? before : now, "build", "--batch", ...named, "--target", "all", "--out", dir];
    const ran = await capture(command, BUILD_LIMITS, ALONE);
    if (ran.ended) throw new Error(`build --batch: ${ran.err}`);
    writeFileSync(join(dir, "reply.txt"), `exit ${ran.code}\n${ran.out.replaceAll(dir, "")}${ran.err.replaceAll(dir, "")}`);
  }
  const [was = [], is = []] = dirs.map((dir) => [...new Bun.Glob("**/*").scanSync({ cwd: dir, dot: true })].sort());
  const same = (f: string) => dirs.map((dir) => Bun.hash(readFileSync(join(dir, f)))).every((h, _, all) => h === all[0]);
  const both = was.filter((f) => is.includes(f));
  console.log(`${both.length} printed files`);
  return [...was.filter((f) => !is.includes(f)), ...is.filter((f) => !was.includes(f)), ...both.filter((f) => !same(f))];
}

async function main(): Promise<number> {
  const { values, positionals } = parseArgs({
    allowPositionals: true,
    options: {
      help: { type: "boolean", short: "h" },
      verbs: { type: "boolean", default: false },
      threads: { type: "string", multiple: true },
      full: { type: "boolean", default: false },
      shard: { type: "string" },
      jobs: { type: "string", default: String(availableParallelism()) },
    },
  });
  const [given, ...names] = positionals;
  if (values.help || given === undefined) {
    console.log(HELP);
    return values.help ? 0 : 2;
  }
  const now = await toolchain(new Tree());
  const isAlone = given === "itself";
  const before = isAlone ? now : resolve(given);
  const files = treeFiles();
  const checked = programs(["lir", ...Object.keys(PRINTERS)]);
  const all = [...checked.map((p) => p.path), ...golden(files)];
  const named = names.length === 0 ? all : all.filter((p) => names.some((n) => p.endsWith(n)));
  if (named.length === 0) throw new Error(`no program is called ${names.join(" or ")}`);
  const chosen = shard(named, values.shard);
  const threads = (values.threads ?? (isAlone ? ["4"] : ["1", "4"])).map(Number);
  const kept = isAlone ? undefined : join(ROOT, "tmp/same", Bun.hash(readFileSync(before)).toString(16));
  const gone = Object.keys(LEFT_OUT).filter((p) => !all.includes(p));
  if (gone.length > 0) throw new Error(`LEFT_OUT names ${gone.join(", ")}, and there is no such program`);
  const both = new Asked(before, now, threads, kept);
  let leftOut = 0;
  const pool = new Pool(Number(values.jobs));
  const ask = (question: Question, of: string) => pool.run(0, () => both.ask(question, of));
  await Promise.all(
    chosen.map(async (program) => {
      const of = sources(program, files);
      const first = ask(tested(program, values.full ? [] : undefined), of);
      if (!values.verbs) return first;
      const [{ decls = [] }, { holes = [] }] = (
        await Promise.all([ask(declares(program), of), ask({ args: ["fill", program, "--json"], threads: true }, of)])
      ).map(result) as [ReturnType<typeof result>, ReturnType<typeof result>];
      const every = questions(
        program,
        decls,
        holes.map((h) => h.name),
        beside(program, files, decls),
        await other(program, decls, (question) => ask(question, of)),
      );
      const rest = asked(program, every);
      leftOut += every.length - rest.length;
      await Promise.all([first, ...rest.map((question) => ask(question, of))]);
    }),
  );
  const parted = values.verbs
    ? await printed(
        before,
        now,
        checked.filter((p) => chosen.includes(p.path)),
      )
    : [];
  for (const file of parted) console.log(`${file}: not printed the same`);
  const { replies, late } = both;
  const differ = both.differ + parted.length;
  const others = `${late === 0 ? "" : `, ${late} without an answer`}${leftOut === 0 ? "" : `, ${leftOut} left out by name`}`;
  console.log(
    `${chosen.length} programs, ${replies} replies, ${threads.join(" and ")} thread(s): ${differ === 0 ? "every one is the same" : `${differ} differ`}${others}`,
  );
  return differ + late === 0 ? 0 : 1;
}

/** The first `fn` or rule that can be changed a little, so changed. Few are asked for: most programs have one early. */
async function other(program: string, decls: Decl[], ask: (question: Question) => Promise<string | undefined>) {
  for (const { decl } of decls.filter((d) => d.kind === "fn" || d.kind === "rule").slice(0, 8)) {
    const source = changed(result(await ask(written(program, decl))).source ?? "");
    if (source !== undefined) return { decl, source };
  }
  return undefined;
}

/** What a program is: its files with their names. */
function sources(program: string, files: string[]): string {
  const own = files.filter((f) => f.startsWith(`${program}/`));
  return own.map((f) => `${f}\n${readFileSync(join(ROOT, f), "utf8")}`).join("\n");
}

if (import.meta.main) {
  process.on("SIGINT", () => {
    endAll();
    process.exit(130);
  });
  try {
    process.exitCode = await main();
  } catch (e) {
    console.error(`src/bin/same: ${(e as Error).message}`);
    process.exitCode = 2;
  }
}
