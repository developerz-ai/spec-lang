// One author, one task, one arm: how many turns and tokens until its own checks are green, and whether the hidden ones are.
// Usage: bin/trial --model <command> [--arm spec-lang|typescript] [--task <name>]... [--turns 8] [--runs 1] [--out <file>]
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { parseArgs } from "node:util";
import { ARMS, type Arm, type Hidden } from "./arms.ts";
import { ask, files, type Message, type Usage } from "./model.ts";
import { readTask, type Task, taskNames } from "./task.ts";

/** How a trial ended: `correct` and `wrong` say what the hidden checks gave once the author's own were green. */
export type Result = "correct" | "wrong" | "never green";

export type Record_ = {
  task: string;
  arm: string;
  model: string;
  run: number;
  /** The characters of what the author read before the task. */
  contextCharacters: number;
  turns: { files: string[]; usage: Usage | null; green: boolean; report: string }[];
  /** `null` when the command did not count in every turn. */
  tokens: Usage | null;
  hidden: Hidden;
  result: Result;
  /** What the author left behind. */
  program: Record<string, string>;
};

export function prompt(task: Task, arm: Arm): string {
  const calls = Object.entries(task.calls).map(([name, call]) => `- \`${arm.signature(name, call)}\``);
  const answer = [
    `Answer with each file whole, in a fence that says its path: \`\`\`${arm.ending} ${task.module}.${arm.ending}`,
    "A file that you do not send again stays as it is. Your answer is checked as long as something is red.",
    "Other checks, which you do not see, are run on the last version. What the task leaves open they do not ask.",
  ];
  const parts = [
    arm.context(),
    "# The task",
    task.says.join("\n"),
    calls.join("\n"),
    "# The answer",
    [...arm.rules(task), ...answer].join("\n"),
  ];
  return parts.filter((part) => part !== "").join("\n\n");
}

export type Asked = { model: string; turns: number; seconds: number; run: number };

export function trial(task: Task, armName: string, { model, turns, seconds, run }: Asked): Record_ {
  const arm = ARMS[armName];
  if (!arm) throw new Error(`no arm ${armName}: one of ${Object.keys(ARMS).join(", ")}`);
  const dir = mkdtempSync(join(tmpdir(), "trial-"));
  try {
    const messages: Message[] = [{ role: "user", content: prompt(task, arm) }];
    const said: Record_["turns"] = [];
    const program: Record<string, string> = {};
    while (said.length < turns && !said.at(-1)?.green) {
      const answer = ask(model, messages, seconds);
      const sent = files(answer.text, arm.ending);
      for (const [path, text] of Object.entries(sent)) {
        program[path] = text;
        mkdirSync(dirname(join(dir, path)), { recursive: true });
        writeFileSync(join(dir, path), text);
      }
      const missing = `There is no file \`${task.module}.${arm.ending}\` in the answer.`;
      const checked = program[`${task.module}.${arm.ending}`] === undefined ? { green: false, report: missing } : arm.check(dir);
      said.push({ files: Object.keys(sent), usage: answer.usage, ...checked });
      messages.push({ role: "assistant", content: answer.text }, { role: "user", content: checked.report });
    }
    const all = said.map((turn) => turn.usage);
    const sum = (key: keyof Usage) => all.reduce((n, usage) => n + (usage?.[key] ?? 0), 0);
    const hidden = said.at(-1)?.green ? arm.hidden(dir, task) : { passed: [], failed: Object.keys(task.hidden) };
    return {
      task: task.name,
      arm: armName,
      model,
      run,
      contextCharacters: arm.context().length,
      turns: said,
      tokens: all.every((usage) => usage !== null) ? { input: sum("input"), output: sum("output") } : null,
      hidden,
      result: !said.at(-1)?.green ? "never green" : hidden.failed.length === 0 ? "correct" : "wrong",
      program,
    };
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

/** A line a trial, for whoever waits. */
export function line(r: Record_): string {
  const tokens = r.tokens ? `${r.tokens.input} in, ${r.tokens.output} out` : "tokens not counted";
  const hidden = `${r.hidden.passed.length} of ${r.hidden.passed.length + r.hidden.failed.length} hidden checks`;
  return `${r.task.padEnd(8)} ${r.arm.padEnd(10)} run ${r.run}: ${r.result}, ${r.turns.length} turns, ${tokens}, ${hidden}`;
}

function main() {
  const { values } = parseArgs({
    options: {
      model: { type: "string" },
      arm: { type: "string", multiple: true },
      task: { type: "string", multiple: true },
      turns: { type: "string", default: "8" },
      runs: { type: "string", default: "1" },
      seconds: { type: "string", default: "600" },
      out: { type: "string" },
    },
  });
  const count = (key: "turns" | "runs" | "seconds") => {
    const n = Number(values[key]);
    if (!Number.isInteger(n) || n < 1) throw new Error(`--${key} is a number from 1 on`);
    return n;
  };
  const model = values.model;
  if (!model) throw new Error("--model names the command that answers: scripts/trials/README.md");
  const [turns, runs, seconds] = [count("turns"), count("runs"), count("seconds")];
  const records: Record_[] = [];
  for (const name of values.task ?? taskNames()) {
    const task = readTask(name);
    for (const arm of values.arm ?? Object.keys(ARMS)) {
      for (let run = 1; run <= runs; run++) {
        const record = trial(task, arm, { model, turns, seconds, run });
        records.push(record);
        console.error(line(record));
      }
    }
  }
  const out = `${JSON.stringify({ turns, seconds, trials: records }, null, 2)}\n`;
  if (values.out) writeFileSync(values.out, out);
  else process.stdout.write(out);
}

if (import.meta.main) {
  try {
    main();
  } catch (e) {
    console.error(`bin/trial: ${e instanceof Error ? e.message : e}`);
    process.exit(2);
  }
}
