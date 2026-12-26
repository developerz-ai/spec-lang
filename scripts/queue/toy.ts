// A toy repository for the tests of the queue, whose `bin/check` keeps the contract of the real one: --fix, --quick, --list,
// --green, --result. A file of tests calls `toys()`, and has a new one for each.
import { afterAll, beforeEach } from "bun:test";
import { chmodSync, cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { WITHOUT_EMPTY_REFUSED } from "../corpus/refused.ts";
import { ROOT } from "../lib/files.ts";
import { withoutGit } from "./git.ts";

export const all = mkdtempSync(join(tmpdir(), "queue-"));
/**
 * Two spaces are a layout to mend. BAD is red, UGLY already in the quick part, ONE and TWO only together; EARLY is red as a
 * lint is, by the file's name in the log alone; WRONG is red in the program of the corpus it is of. SLOW takes for ever, STOP
 * ends without an answer, as LEFT and RIGHT do together, which do not compile. Leg far reads near.txt too, and a landing asks
 * it for changes of far.txt only, or when nobody says what changes. A number in the queue's file `hold` keeps that run, counted from 1, and all after it
 * from going on. LITTER is a test that writes into the repository, a new file and one that is there. ODD is red on GitHub
 * alone. A program that says `RUNS ts` is run by that side, whatever its `refused` says. Leg printed wants every `x.src` in
 * capitals in `x.gen`; what mends that has to be built, and does so in the queue's file `built`.
 */
const CHECK = `
import { appendFileSync, copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { parseArgs } from "node:util";
const flags = Object.fromEntries(["landing", "fix", "quick", "front", "list", "force", "green"].map((f) => [f, { type: "boolean" }]));
const files = Object.fromEntries(["changed", "known", "result"].map((f) => [f, { type: "string" }]));
const { values, positionals } = parseArgs({ allowPositionals: true, options: { ...flags, ...files } });
const gen = (f) => f.replace(".src", ".gen");
const list = (dir) => (existsSync(dir) ? readdirSync(dir) : []);
const texts = list(".").filter((f) => f.endsWith(".txt"));
const mended = [];
const sources = list(".").filter((f) => f.endsWith(".src"));
const stale = sources.filter((f) => !existsSync(gen(f)) || readFileSync(gen(f), "utf8") !== readFileSync(f, "utf8").toUpperCase());
if (values.fix && !values.quick && (positionals.length === 0 || positionals.includes("printed"))) {
  appendFileSync("../built", "x");
  for (const f of stale.splice(0)) {
    writeFileSync(gen(f), readFileSync(f, "utf8").toUpperCase());
    mended.push(gen(f));
  }
}
if (values.fix) {
  for (const f of texts) {
    const text = readFileSync(f, "utf8");
    if (!/ {2,}/.test(text)) continue;
    writeFileSync(f, text.replace(/ {2,}/g, " "));
    mended.push(f);
  }
  if (existsSync("src")) {
    const refused = () => list("src/corpus").map((p) => "src/corpus/" + p + "/refused").filter((f) => existsSync(f));
    const had = refused();
    Bun.spawnSync(["bash", "-c", ${JSON.stringify(WITHOUT_EMPTY_REFUSED)}]);
    mended.push(...had.filter((f) => !refused().includes(f)));
  }
}
if (values.green) {
  appendFileSync("../remembered", positionals.join(" ") + "\\n");
  process.exit(0);
}
const word = (w) => texts.filter((f) => readFileSync(f, "utf8").includes(w));
if (word("STOP").length > 0) {
  console.log("no space left");
  process.exit(1);
}
if (!values.quick && word("LEFT").length > 0 && word("RIGHT").length > 0) {
  console.log(["error: no such name", ...word("RIGHT").map((f) => "  --> " + f + ":1:7"), ...Array(50).fill("  | and so on")].join("\\n"));
  process.exit(1);
}
const changed = values.changed && readFileSync(values.changed, "utf8").split("\\n");
if (values.changed) copyFileSync(values.changed, "../changed");
if (!values.quick && !values.list) {
  appendFileSync("../runs", positionals.join(" ") + "\\n");
  const nth = readFileSync("../runs", "utf8").split("\\n").length - 1;
  while (existsSync("../hold") && nth >= Number(readFileSync("../hold", "utf8"))) await Bun.sleep(10);
  for (const f of list("pocs")) {
    mkdirSync(\`pocs/\${f}/tmp\`, { recursive: true });
    writeFileSync(\`pocs/\${f}/tmp/x\`, "built");
  }
}
const wrong = list("src/corpus").filter((p) => readFileSync(\`src/corpus/\${p}/main.slg\`, "utf8").includes("WRONG"));
const together = word("ONE").length > 0 && word("TWO").length > 0 ? ["one and two"] : [];
const ugly = word("UGLY").map((f) => "ugly " + f);
const odd = process.env.ON_GITHUB ? word("ODD").map((f) => "odd " + f) : [];
const overtaken = () =>
  list("src/corpus").flatMap((p) => {
    const refused = \`src/corpus/\${p}/refused\`;
    const runs = (readFileSync(\`src/corpus/\${p}/main.slg\`, "utf8").match(/RUNS (.*)/)?.[1] ?? "none").split(" ");
    const lines = existsSync(refused) ? readFileSync(refused, "utf8").split("\\n") : [];
    const late = lines.filter((line) => runs.includes(line.split(" ")[0]));
    if (late.length === 0) return [];
    if (!values.fix) return late.map((line) => p + " on " + line.split(" ")[0]);
    writeFileSync(refused, lines.filter((line) => !late.includes(line)).join("\\n"));
    mended.push(refused);
    return [];
  });
const legs = {
  early: () => ({ red: word("EARLY").length > 0, failed: [], says: word("EARLY").map((f) => f + ":1: a layout") }),
  toy: () => ({ failed: [...word("BAD").map((f) => "bad " + f), ...odd, ...together, ...ugly] }),
  corpus: () => ({ failed: [...wrong.map((p) => p + " on cpp"), ...overtaken()], says: ["longest runs: every program there is"] }),
  printed: () => ({ failed: stale }),
  far: () => ({ red: word("FAR").some((f) => ["far.txt", "near.txt"].includes(f)), failed: [] }),
};
if (values.quick) for (const l of ["early", "corpus", "printed", "far"]) delete legs[l];
if (values.quick) legs.toy = () => ({ failed: ugly });
if (values.landing && changed && !changed.includes("far.txt")) delete legs.far;
if (values.list) {
  const due = Object.keys(legs).filter((leg) => positionals.length === 0 || positionals.includes(leg));
  writeFileSync(values.result, JSON.stringify({ asked: [], red: [], mended, due }));
  process.exit(0);
}
// How much leg toy asked, where that is new: run.ts writes it here, and on GitHub.
if (word("COUNTS").length > 0 && !values.quick && positionals.concat("toy")[0] === "toy") {
  const file = "scripts/gate/asked/toy.txt";
  const text = word("COUNTS").length + " texts\\n";
  if (!existsSync(file) || readFileSync(file, "utf8") !== text) {
    mkdirSync("scripts/gate/asked", { recursive: true });
    writeFileSync(file, text);
    mended.push(file);
  }
}
const known = values.known && JSON.parse(readFileSync(values.known, "utf8"));
const [asked, red] = [[], []];
mkdirSync("tmp", { recursive: true });
for (const [leg, run] of Object.entries(legs)) {
  if (positionals.length > 0 && !positionals.includes(leg)) continue;
  if (leg === "toy" && !values.quick && word("SLOW").length > 0) {
    const child = Bun.spawn(["sleep", "300"]);
    writeFileSync("../slow", String(child.pid));
    await child.exited;
  }
  const { failed, red: isRed = failed.length > 0, says = [] } = run();
  asked.push(leg);
  if (!isRed) continue;
  const log = process.cwd() + "/tmp/" + leg + ".log";
  writeFileSync(log, [...failed.map((f) => "wrong: " + f), ...says].join("\\n") + "\\n");
  red.push({ leg, failed, log });
  if (known && (failed.length > 0 ? failed.map((f) => leg + ": " + f) : [leg]).some((name) => !known.includes(name))) break;
}
if (word("LITTER").length > 0) for (const f of ["left.txt", "base.txt"]) appendFileSync(f, "by a test\\n");
writeFileSync(values.result, JSON.stringify({ asked, red, mended, flaky: word("FLAKY").length > 0 ? ["x::y a_test"] : [] }));
process.exit(red.length > 0 ? 1 : 0);
`;

/** The repository of the test that runs, and its number. */
export let home = "";
export let n = 0;
export const env = {
  ...withoutGit(),
  CI: "1", // no toy tidies the disk of whoever runs it: lib/disk.ts
  GIT_AUTHOR_NAME: "a",
  GIT_AUTHOR_EMAIL: "a@example.com",
  GIT_COMMITTER_NAME: "a",
  GIT_COMMITTER_EMAIL: "a@example.com",
  TMPDIR: all, // whoever is killed here leaves what it had there
};
export const git = (...args: string[]): string =>
  Bun.spawnSync(["git", ...args], { cwd: home, env })
    .stdout.toString()
    .trim();
export const copy = (name: string): string => join(home, ".claude/worktrees", name);
export const read = (file: string): string => readFileSync(file, "utf8");
export const onBranch = (file: string): string => git("show", `queue:${file}`);
export const titles = (): string[] => git("log", "--format=%s", "queue").split("\n");

export async function until(what: () => boolean): Promise<void> {
  for (const end = Date.now() + 60_000; !what(); await Bun.sleep(20)) if (Date.now() > end) throw new Error(`never: ${what}`);
}

/** Runs a command of the toy repository, or of a worktree of it. */
export const start = (folder: string, command: string, ...args: string[]) => startIn(folder, folder, command, ...args);
export function startIn(cwd: string, folder: string, command: string, ...args: string[]) {
  const child = Bun.spawn([join(folder, "bin", command), ...args], { cwd, env, stdout: "pipe", stderr: "pipe" });
  const answer = Promise.all([child.exited, new Response(child.stdout).text(), new Response(child.stderr).text()]);
  return { child, done: answer.then(([code, out, err]) => ({ code, out: out + err })) };
}
export type Started = ReturnType<typeof startIn>;
export const take = (name: string) => start(home, "take", name).done;
export const land = (name: string, message = `from ${name}`) => start(copy(name), "land", message).done;

export const waits = (name: string) => until(() => existsSync(join(home, `tmp/queue/tickets/${name}.json`)));
export const write = (name: string, files: Record<string, string>) => {
  for (const [file, text] of Object.entries(files)) {
    mkdirSync(dirname(join(copy(name), file)), { recursive: true });
    writeFileSync(join(copy(name), file), text);
  }
};
/** What the gate was asked in each run, by the names of the legs; an empty line is all of them. */
export const runs = (): string[] => read(join(home, "tmp/queue/runs")).split("\n").slice(0, -1);

/** Holds the queue by a lock of our own, so that who hands in waits; gives what lets go. */
export async function hold(): Promise<() => void> {
  const lock = join(home, "tmp/queue/lock");
  mkdirSync(join(home, "tmp/queue"), { recursive: true });
  const holder = Bun.spawn([
    "bun",
    "-e",
    `await (await import(${JSON.stringify(join(ROOT, "scripts/lib/lock.ts"))})).tryLock(process.argv[1]); await Bun.sleep(1e6)`,
    lock,
  ]);
  await until(() => existsSync(lock));
  return () => holder.kill();
}

/**
 * Copies with files of their own, handed in one after the other while the queue is held, so that they meet in one run.
 * `from` is the folder they are all started in, if it is not each its own, and is gone by then.
 */
export async function together(files: Record<string, Record<string, string>>, from?: string) {
  for (const [name, own] of Object.entries(files)) {
    if (!existsSync(copy(name))) await take(name);
    write(name, own);
  }
  const release = await hold();
  const answers = [];
  for (const name of Object.keys(files)) {
    answers.push(startIn(from ?? copy(name), copy(name), "land", `from ${name}`).done.then((a) => ({ name, ...a })));
    await waits(name);
  }
  if (from) rmSync(from, { recursive: true });
  release();
  return Object.fromEntries((await Promise.all(answers)).map((a) => [a.name, a]));
}
export const says = (answers: Record<string, { out: string }>): string =>
  Object.values(answers)
    .map((a) => a.out)
    .join("");

const NEEDS = [
  "bin/take",
  "bin/land",
  "scripts/queue",
  "scripts/tidy.ts",
  "scripts/gate/again.ts",
  "scripts/gate/numbers.ts",
  "scripts/lib",
  "scripts/claude/saved.ts",
  "scripts/try",
  "scripts/pr",
  "scripts/docs/private.ts",
  "scripts/setup/bun",
];

export function toys(): void {
  afterAll(() => rmSync(all, { recursive: true, force: true }));
  beforeEach(() => {
    home = join(all, String(n++));
    mkdirSync(join(home, "bin"), { recursive: true });
    for (const file of NEEDS) cpSync(join(ROOT, file), join(home, file), { recursive: true });
    writeFileSync(join(home, "bin/check.ts"), CHECK);
    writeFileSync(join(home, "bin/check"), '#!/bin/sh\ncd "$(dirname "$0")/.." && exec bun bin/check.ts "$@"\n');
    chmodSync(join(home, "bin/check"), 0o755);
    mkdirSync(join(home, "scripts/gate"), { recursive: true });
    writeFileSync(
      join(home, "scripts/gate/mends.ts"),
      'console.log(JSON.stringify({ now: ["early", "toy", "corpus", "far"], built: ["printed"] }));\n',
    );
    writeFileSync(join(home, ".gitignore"), "tmp/\n.claude/worktrees/\n");
    writeFileSync(join(home, "base.txt"), "1\n2\n3\n4\n5\n");
    git("init", "-q", "-b", "main");
    git("add", "-A");
    git("commit", "-qm", "start");
  });
}
