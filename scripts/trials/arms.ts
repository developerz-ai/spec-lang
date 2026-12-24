// The arms of the trials: what an author is given beside the task, how what comes back is checked, and how the hidden
// checks are written there. `docs/idea/19-density-and-experiments.md` says what each arm is for.
import { spawnSync } from "node:child_process";
import { readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { milliseconds, type Step, type Task, type Type, type Value } from "./task.ts";

export type Checked = { green: boolean; report: string };
export type Hidden = { passed: string[]; failed: string[] };

export type Arm = {
  /** The ending of its source files, and the word behind the fence. */
  ending: "slg" | "ts";
  /** What an author reads before the first task: every token of it is counted. */
  context(): string;
  /** The rules of the answer that only this arm has. */
  rules(task: Task): string[];
  signature(name: string, call: Task["calls"][string]): string;
  /** What the author's own checks say. */
  check(dir: string): Checked;
  hidden(dir: string, task: Task): Hidden;
};

const ROOT = join(import.meta.dir, "../..");
const TSC = join(ROOT, "scripts/node_modules/typescript/lib/tsc.js");
/** The most of a report that goes back to the author. */
const REPORT = 6000;
/** An author's program that never ends is a wrong one. */
const SECONDS = 60;

function run(command: string[], cwd: string): { code: number; out: string } {
  const [program = "", ...args] = command;
  const done = spawnSync(program, args, { cwd, encoding: "utf8", timeout: SECONDS * 1000, maxBuffer: 64 * 1024 * 1024 });
  if ((done.error as NodeJS.ErrnoException | undefined)?.code === "ENOENT") throw new Error(`${program} is not here`);
  const late = done.signal ? `\nstopped after ${SECONDS} s\n` : "";
  return { code: done.status ?? 1, out: `${done.stdout}${done.stderr}${late}` };
}

const short = (text: string) => (text.length > REPORT ? `${text.slice(0, REPORT)}\n(${text.length - REPORT} more characters)` : text);

const compiler = () => process.env.SPEC_LANG ?? "spec-lang";

type Reply = { ok: boolean; result?: { counts?: { passed: number }; checks?: { check: string; status: string }[] } };

export const ARMS: Record<string, Arm> = {
  "spec-lang": {
    ending: "slg",
    context: () => readFileSync(join(ROOT, "docs/idea/01-language-card.md"), "utf8"),
    rules: (task) => [
      `Write the module \`${task.module}\` in spec-lang, the language of the card above, as the file \`${task.module}.slg\`, with its tests and laws.`,
      "Each call below is a `pub fn` or a `pub rule` with these names and parameters. A refusal is a failure with the name that is given.",
      "Your file is checked with `spec-lang test`, and what it reports comes back to you.",
    ],
    signature: (name, call) => {
      const takes = Object.entries(call.takes).map(([name, type]) => `${name}: ${type}`);
      return `${name}(${takes.join(", ")})${call.gives ? ` -> ${call.gives}` : ""}`;
    },
    check: (dir) => {
      const { code, out } = run([compiler(), "test", ".", "--no-cache"], dir);
      const report = out
        .split("\n")
        .filter((line) => !/^ *pass /.test(line))
        .join("\n");
      const checks = Number(/^\d+ checks?: (\d+) passed/m.exec(out)?.[1] ?? 0);
      if (code === 0 && checks === 0) return { green: false, report: "There is no check: write tests and laws." };
      return { green: code === 0, report: short(report) };
    },
    hidden: (dir, task) => {
      const file = join(dir, "hidden_checks.slg");
      writeFileSync(file, inSpecLang(task));
      const { out } = run([compiler(), "test", ".", "hidden_checks", "--no-cache", "--json"], dir);
      rmSync(file);
      let reply: Reply = { ok: false };
      try {
        reply = JSON.parse(out) as Reply;
      } catch {
        // A crash passes nothing.
      }
      const green = new Set((reply.result?.checks ?? []).filter((c) => c.status === "pass").map((c) => c.check.split(".").pop() ?? ""));
      return parted(task, (check) => green.has(check));
    },
  },
  typescript: {
    ending: "ts",
    context: () => "",
    rules: (task) => [
      `Write the module \`${task.module}\` in TypeScript as the file \`${task.module}.ts\`, and its tests for \`bun test\` as \`${task.module}.test.ts\`.`,
      "Each call below is an exported function with these names and parameters. A refusal is `throw new Error(name)` with the name that is given. What the program remembers is in variables of the module.",
      'The time is `now()` in milliseconds, from `import { now } from "./clock.ts"`; a test moves it with `advance(ms)` of the same file. The file is there, and no other clock is asked.',
      "Your files are checked with `tsc --strict` and `bun test`, and what they report comes back to you.",
    ],
    signature: (name, call) => {
      const type = (t?: Type) => (t === undefined ? "void" : t === "Int" ? "number" : "string");
      const takes = Object.entries(call.takes).map(([name, t]) => `${name}: ${type(t)}`);
      return `${name}(${takes.join(", ")}): ${type(call.gives)}`;
    },
    check: (dir) => {
      writeFileSync(join(dir, "clock.ts"), CLOCK);
      const files = readdirSync(dir).filter((f) => f.endsWith(".ts"));
      if (!files.some((f) => f.endsWith(".test.ts"))) return { green: false, report: "There is no check: write tests." };
      const flags = ["--noEmit", "--strict", "--skipLibCheck", "--allowImportingTsExtensions"];
      const types = ["--target", "esnext", "--module", "esnext", "--moduleResolution", "bundler"];
      const own = ["--typeRoots", join(ROOT, "scripts/node_modules/@types"), "--types", "bun"];
      const typed = run([process.execPath, TSC, ...flags, ...types, ...own, ...files], dir);
      if (typed.code !== 0) return { green: false, report: short(typed.out) };
      const tested = run([process.execPath, "test"], dir);
      return { green: tested.code === 0, report: short(tested.out) };
    },
    hidden: (dir, task) => {
      writeFileSync(join(dir, "clock.ts"), CLOCK);
      const file = join(dir, "hidden_checks.ts");
      writeFileSync(file, inTypeScript(task));
      // Each in a process of its own: what the module remembers begins anew.
      const passes = (check: string) => run([process.execPath, file, check], dir).code === 0;
      const hidden = parted(task, passes);
      rmSync(file);
      return hidden;
    },
  },
};

const CLOCK = readFileSync(join(import.meta.dir, "known/clock.ts"), "utf8");

function parted(task: Task, passes: (check: string) => boolean): Hidden {
  const checks = Object.keys(task.hidden);
  const passed = checks.filter(passes);
  return { passed, failed: checks.filter((check) => !passed.includes(check)) };
}

/** The hidden checks as a module of tests. */
export function inSpecLang(task: Task): string {
  const text = (v: Value) => (typeof v === "number" ? `${v}` : JSON.stringify(v).replaceAll("{", "\\{"));
  const line = (step: Step) => {
    if ("after" in step) return `  clock.advance(${step.after});`;
    const names = Object.keys(task.calls[step.call]?.takes ?? {});
    const args = step.with.map((v, i) => (i === 0 ? text(v) : `${names[i]}: ${text(v)}`));
    const end = step.fails ? ` -> fail ${step.fails}` : step.gives === undefined ? "" : ` -> ${text(step.gives)}`;
    return `  ${task.module}.${step.call}(${args.join(", ")})${end};`;
  };
  const tests = Object.entries(task.hidden).map(([check, steps]) => `test ${check} = {\n${steps.map(line).join("\n")}\n}\n`);
  return `use ${task.module};\n\n${tests.join("\n")}`;
}

/** The same as a program that runs the one it is told, and ends with 1 when it does not hold. */
export function inTypeScript(task: Task): string {
  const line = (step: Step) => {
    if ("after" in step) return `    advance(${milliseconds(step.after)});`;
    const call = `() => it.${step.call}(${step.with.map((v) => JSON.stringify(v)).join(", ")})`;
    if (step.fails) return `    refuses(${call}, ${JSON.stringify(step.fails)});`;
    return step.gives === undefined ? `    (${call})();` : `    gives(${call}, ${JSON.stringify(step.gives)});`;
  };
  const checks = Object.entries(task.hidden).map(([check, steps]) => `  ${check}: () => {\n${steps.map(line).join("\n")}\n  },`);
  return `import { advance } from "./clock.ts";
import * as it from "./${task.module}.ts";

function gives(call: () => unknown, value: unknown) {
  const got = call();
  if (got !== value) throw new Error(\`it gave \${got}, not \${value}\`);
}

function refuses(call: () => unknown, name: string) {
  let got = "no refusal";
  try {
    call();
  } catch (e) {
    got = e instanceof Error ? e.message : String(e);
  }
  if (got !== name) throw new Error(\`it gave \${got}, not \${name}\`);
}

const checks: Record<string, () => void> = {
${checks.join("\n")}
};

const check = checks[process.argv[2] ?? ""];
if (!check) throw new Error("no such check");
check();
`;
}
