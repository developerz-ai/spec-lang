// What a strict reader of a target's language says of the programs printed in it: its type checker and its linter, as
// the printed projects configure them. A program that behaves right can still be one nobody would take.
import { copyFileSync, existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { ROOT } from "../lib/files.ts";
import { filesUnder, keep } from "./files.ts";
import { lastLines, objects } from "./judge.ts";
import type { Ran } from "./process.ts";

/** Runs a command in a directory and counts what it cost. */
export type Runner = (command: string[], cwd: string) => Promise<Ran>;

/** By program, what is wrong with it: a program without complaints is not in it. */
export type Complaints = Map<string, string[]>;

/** What a reader is asked about. */
export type Asked = {
  /** The folder of the printed projects, each in one by the name of its program: a batch, or apps that stand alone. */
  project: string;
  /** `path`: its source, from the root of the repository. */
  programs: { name: string; path: string }[];
  /** The binary that has printed them. */
  spec: string;
  /** Whether what a printed gate lets pass counts too. */
  warnings: boolean;
};
export type Reader = (asked: Asked, run: Runner) => Promise<Complaints>;

/** The targets whose language has such tools. */
export const READERS: Record<string, Reader> = { ts: typescript, ruby, rust, cpp };

/** So many programs are in one type check. All of the corpus at once needs more memory than Node gives a process. */
export const LOT = 60;

/**
 * One type check for many programs, since they share a part that it reads once, and the linter once for each, since
 * every program brings its own configuration. The tools are the ones a printed project pins.
 */
async function typescript({ project, programs, warnings }: Asked, run: Runner): Promise<Complaints> {
  const names = programs.map((p) => p.name);
  const [first] = names;
  if (first === undefined) return new Map();
  for (const f of ["package.json", "bun.lock"]) copyFileSync(join(project, first, f), join(project, f));
  const installed = await run(["bun", "install", "--frozen-lockfile", "--silent"], project);
  if (installed.code !== 0) throw new Error(`ts: \`bun install\` failed\n${lastLines(installed.err, 15).join("\n")}`);

  const tool = (name: string, ...args: string[]) => ["bunx", "--no-install", name, ...args];
  const lint = tool("biome", "check", "--colors=off", ...(warnings ? ["--error-on-warnings"] : []), ".");
  /** One lot after the other, so that no two of them are in memory. */
  const check = async (): Promise<Complaints> => {
    const all: Complaints = new Map();
    for (let from = 0; from < names.length; from += LOT) {
      const include = names.slice(from, from + LOT).flatMap((n) => [`${n}/src/**/*.ts`, `${n}/test/**/*.ts`]);
      keep(join(project, "tsconfig.json"), JSON.stringify({ extends: `./${first}/tsconfig.json`, include }));
      const types = await run(tool("tsc", "--noEmit", "--pretty", "false", "-p", "."), project);
      const errors = typeErrors(types.out);
      if (types.code !== 0 && errors.size === 0) throw new Error(`ts: \`tsc\` failed\n${lastLines(types.err || types.out, 15).join("\n")}`);
      for (const [name, lines] of errors) add(all, name, lines);
    }
    return all;
  };
  const [complaints, ...lints] = await Promise.all([check(), ...names.map((n) => run(lint, join(project, n)))]);
  for (const [i, name] of names.entries()) {
    const said = lints[i];
    if (said !== undefined && said.code !== 0) add(complaints, name, lastLines(said.err || said.out, 25));
  }
  return complaints;
}

/** Compiles every file it is given; `ruby -c` takes the first and says nothing of the others. */
const COMPILES = "ARGV.each { |file| RubyVM::InstructionSequence.compile_file(file) }";

/** Whether all files of a program compile without a warning. A printed gate ends at a warning as at an error. */
async function ruby({ project, programs }: Asked, run: Runner): Promise<Complaints> {
  const complaints: Complaints = new Map();
  const ask = async ({ name }: { name: string }): Promise<void> => {
    const files = filesUnder(join(project, name)).filter((f) => f.endsWith(".rb"));
    const said = await run(["ruby", "-w", "-e", COMPILES, ...files], join(project, name));
    if (said.code !== 0 || said.err !== "") add(complaints, name, lastLines(said.err || said.out, 25));
  };
  await Promise.all(programs.map(ask));
  return complaints;
}

/** Clippy, as a printed gate asks it: once for all programs of a batch, which share a runtime, and once for each app. */
async function rust({ project, programs }: Asked, run: Runner): Promise<Complaints> {
  const complaints: Complaints = new Map();
  const ask = async (cwd: string, packages: string[], of: (id: string) => string | undefined): Promise<void> => {
    const clippy = ["cargo", "clippy", "--release", "--all-targets", "--quiet", "--keep-going", "--message-format=json"];
    const said = await run([...clippy, "--target-dir", "target", ...packages, "--", "-D", "warnings"], cwd);
    let found = 0;
    for (const { package_id: id, message } of objects(said.out) as {
      package_id?: string;
      message?: { level: string; rendered: string };
    }[]) {
      const name = message?.level === "error" ? of(id ?? "") : undefined;
      if (name === undefined || message === undefined) continue;
      found++;
      // A crate and its tests say the same.
      const lines = lastLines(message.rendered, 25);
      if (!complaints.get(name)?.join("\n").includes(lines.join("\n"))) add(complaints, name, lines);
    }
    if (said.code !== 0 && found === 0) throw new Error(`rust: \`cargo clippy\` failed\n${lastLines(said.err, 15).join("\n")}`);
  };
  if (existsSync(join(project, "Cargo.toml"))) {
    if (programs.length === 0) return complaints;
    const of = new Map(programs.map((p) => [`program-${p.name}`, p.name]));
    await ask(
      project,
      programs.flatMap((p) => ["-p", `program-${p.name}`]),
      (id) => of.get(/#([^@]+)@/.exec(id)?.[1] ?? ""),
    );
  } else await Promise.all(programs.map(({ name }) => ask(join(project, name), [], () => name)));
  return complaints;
}

/** The layout. A batch has none, for laying it out takes longer than compiling it, so each of its programs is printed alone. */
async function cpp({ project, programs, spec }: Asked, run: Runner): Promise<Complaints> {
  const complaints: Complaints = new Map();
  const ask = async ({ name, path }: { name: string; path: string }): Promise<void> => {
    let dir = join(project, name);
    if (!existsSync(join(dir, ".clang-format"))) {
      dir = join(project, "laid-out", name);
      const printed = await run([spec, "build", path, "--target", "cpp", "--tests", "--out", dir], ROOT);
      if (printed.code !== 0) return add(complaints, name, lastLines(printed.err || printed.out, 25));
    }
    const files = filesUnder(dir, new Set(["build"])).filter((f) => /\.[ch]pp$/.test(f));
    const said = await run(["clang-format", "--dry-run", "--Werror", ...files], dir);
    if (said.code !== 0) add(complaints, name, lastLines(said.err, 25));
  };
  await Promise.all(programs.map(ask));
  return complaints;
}

/** The errors of a type check of a batch project: `f01-records/src/m.ts(3,5): error TS2322: ...`. */
export function typeErrors(output: string): Complaints {
  const complaints: Complaints = new Map();
  for (const line of output.split("\n")) {
    const [, program, error] = /^([^/\s]+)\/(\S+\(\d+,\d+\): error .*)$/.exec(line) ?? [];
    if (program !== undefined && error !== undefined) add(complaints, program, [error]);
  }
  return complaints;
}

function add(complaints: Complaints, program: string, lines: string[]): void {
  complaints.set(program, [...(complaints.get(program) ?? []), ...lines]);
}

/** What a result depends on besides the printed files: how a target's programs are read. */
export const readerKey = (target: string): string => (target in READERS ? readFileSync(import.meta.path, "utf8") : "");
