// Apps of several shapes and names, each in every language: its own gate is green as it is printed, and the file that
// somebody starts, the name in its help and the variables by which it is told something are of one name. It is started from
// a shell, as its user does it.
// Usage: bun scripts/printed/apps.ts <ts|ruby|rust|cpp>...
// Exit 0 when each app is right, 1 otherwise, 2 on usage.
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, join, resolve } from "node:path";
import { asked } from "../lib/asked.ts";
import { ROOT } from "../lib/files.ts";
import { areLanguages, LANGUAGES } from "./faults.ts";
import { settled } from "./settled.ts";

type App = {
  app: string;
  /** What it names in `rules:`; without `mark` it has no command, and only its gate is asked. */
  rules: string;
  /** What `@bin` says; without it the app has no such note. */
  bin?: string;
  file: string;
  /** What its variables begin with. */
  variables: string;
};

/**
 * Cargo takes no `.` in the name of an executable, and a shell sets no variable with a `-` or a `.` in it, or a digit first.
 * The tests that a runtime brings along ask the app that they are in: the first command may have a parameter with a label or
 * a default, there may be one alone, or none, and a state may begin with a number that no store takes.
 */
export const APPS: App[] = [
  { app: "TallyMarks", rules: "join, mark", file: "tally-marks", variables: "TALLY_MARKS" },
  { app: "Dotted", rules: "add, mark", bin: "a.b", file: "a.b", variables: "A_B" },
  { app: "Digit", rules: "mark", bin: "7-up", file: "7-up", variables: "_7_UP" },
  { app: "Quiet", rules: "quiet.sweep", bin: "quiet", file: "quiet", variables: "QUIET" },
];

/** A module whose state begins with a number that no store takes. */
export const quiet = `state big: Int = 9007199254740993;

@uses(big.write)
@on(every(1h))
pub rule sweep() = {
  big = big + 1;
}
`;

/** One program with these apps. */
export const program = (lang: string): string => `use cli;
use quiet;

state marks: Int = 0;

@access(true)
@on(cli("mark"))
rule mark() = {
  marks = marks + 1;
  out.line("{marks}");
}

@access(true)
@on(cli("add"))
rule add(by: Int = 1, to: Text) = {
  marks = marks + by;
  out.line("{to}: {marks}");
}

@access(true)
@on(cli("join"))
rule join(@pii mail: Text, name: Text) = {
  marks = marks + 1;
  out.line("welcome {name}");
}

test one = {
  mark();
  marks -> 1;
}
${APPS.map(({ app, rules, bin }) => `\n@target(${lang})\n${bin === undefined ? "" : `@bin("${bin}")\n`}@store(file("kept.json"))\napp ${app}(rules: [${rules}]);\n`).join("")}`;

type Ran = { code: number; out: string; err: string };

async function run(cwd: string, command: string[]): Promise<Ran> {
  const child = Bun.spawn(command, { cwd, stdin: "ignore", stdout: "pipe", stderr: "pipe" });
  const [out, err, code] = await Promise.all([new Response(child.stdout).text(), new Response(child.stderr).text(), child.exited]);
  return { code, out, err };
}

/** The file that `spec-lang build` says to start, of each app by its directory. */
export const startsOf = (said: string): string[] => [...said.matchAll(/^start it: .* && (.*)$/gm)].map((m) => m[1] ?? "");

/** What is wrong with the app of that name, whose file is `exe`; empty when it answers to it. */
export async function problems({ rules, file, variables }: App, exe: string, dir: string): Promise<string[]> {
  const found: string[] = [];
  const is = (what: string, got: string | number | undefined, want: string | number | undefined) => {
    if (got !== want) found.push(`${what}: ${JSON.stringify(got)}, not ${JSON.stringify(want)}`);
  };
  is("its file", basename(exe), file);
  if (!rules.includes("mark")) return found;
  const help = await run(dir, [exe, "--help"]);
  is("its help", help.out.split("\n")[0], `usage: ${file} <command> [args]`);
  is("the end of its help", help.code, 0);
  const line = `${variables}_STORE=other.json ${variables}_LOG=calls.log '${exe}' mark`;
  for (const count of ["1\n", "2\n"]) {
    const { code, out, err } = await run(dir, ["sh", "-c", line]);
    is(line, out + err, count);
    is(`the end of ${line}`, code, 0);
  }
  const kept = (name: string) => {
    try {
      return readFileSync(join(dir, name), "utf8");
    } catch {
      return undefined;
    }
  };
  is("the store that the variable names", kept("other.json"), '{"version":1,"marks":2}\n');
  const calls = kept("calls.log")
    ?.split("\n")
    .filter((entry) => entry.includes('"rule":"tally.mark"'));
  is("the calls in the log that the variable names", `${calls?.length}`, "2");
  is("the store that no variable names", kept("kept.json"), undefined);
  return found;
}

/** Asks one language; gives the apps that are not right. */
async function ask(slg: string, lang: string, work: string): Promise<string[]> {
  const [src, out] = [join(work, lang, "src"), join(work, lang, "out")];
  mkdirSync(src, { recursive: true });
  writeFileSync(join(src, "tally.slg"), program(lang));
  writeFileSync(join(src, "quiet.slg"), quiet);
  const built = await run(ROOT, [slg, "build", src, "--out", out]);
  if (built.code !== 0) throw new Error(`${lang}: ${built.err}`);
  const starts = startsOf(built.out + built.err);
  const wrong: string[] = [];
  for (const one of APPS) {
    const app = join(out, one.app);
    const exe = starts.map((path) => resolve(ROOT, path)).find((path) => path.startsWith(`${app}/`));
    const gate = await run(app, [join(app, "bin/check")]);
    const calls = join(work, lang, one.app);
    mkdirSync(calls);
    const found =
      gate.code !== 0
        ? [`bin/check ends with ${gate.code}`, `${gate.out}${gate.err}`.trim().split("\n").slice(-30).join("\n    ")]
        : exe === undefined
          ? ["`spec-lang build` does not say how it is started"]
          : await problems(one, exe, calls);
    const says = `${lang}, app ${one.app}${one.bin === undefined ? "" : `, @bin("${one.bin}")`}`;
    console.log(`${found.length === 0 ? "✔" : "✗"} ${says}${found.map((f) => `\n    ${f}`).join("")}`);
    if (found.length > 0) wrong.push(says);
  }
  return wrong;
}

if (import.meta.main) {
  const langs = process.argv.slice(2);
  if (!areLanguages(langs)) {
    console.error(`usage: bun scripts/printed/apps.ts <${Object.keys(LANGUAGES).join("|")}>..., each once`);
    process.exit(2);
  }
  const built = Bun.spawnSync([join(ROOT, "bin/toolchain")]);
  if (!built.success) throw new Error(built.stderr.toString());
  const work = mkdtempSync(join(tmpdir(), "apps-"));
  try {
    const wrong = (await settled(langs.map((lang) => ask(built.stdout.toString().trim(), lang, work)))).flat();
    asked(langs.length * APPS.length, "printed apps of several shapes");
    if (wrong.length > 0) console.error(`not right: ${wrong.join("; ")}`);
    process.exitCode = wrong.length > 0 ? 1 : 0;
  } finally {
    rmSync(work, { recursive: true });
  }
}
