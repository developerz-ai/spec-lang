import { afterAll, expect, test } from "bun:test";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { ARMS, inSpecLang, inTypeScript } from "./arms.ts";
import { files, read } from "./model.ts";
import { line, prompt, trial } from "./run.ts";
import { milliseconds, readTask, type Task, taskNames } from "./task.ts";

const dir = mkdtempSync(join(tmpdir(), "trials-"));
afterAll(() => rmSync(dir, { recursive: true, force: true }));

const known = (file: string) => readFileSync(join(import.meta.dir, "known", file), "utf8");
const fence = (path: string, text: string) => `Here it is.\n\n\`\`\`ts ${path}\n${text}\`\`\`\n`;
const TESTED = 'import { expect, test } from "bun:test";\n\ntest("one", () => {\n  expect(1).toBe(1);\n});\n';

/** A model that says the same thing in the same turn every time: `answers[0]` first, the last one from then on. */
function fake(name: string, answers: { text: string; usage?: { input: number; output: number } }[]): string {
  const file = join(dir, `${name}.ts`);
  const program = `const answers = ${JSON.stringify(answers)};
const { messages } = JSON.parse(await Bun.stdin.text());
const turn = messages.filter((m) => m.role === "assistant").length;
if (messages.at(-1).role !== "user") throw new Error("it is not my turn");
console.log(JSON.stringify(answers[Math.min(turn, answers.length - 1)]));
`;
  writeFileSync(file, program);
  return `${process.execPath} ${file}`;
}

const asked = (model: string, turns = 3) => ({ model, turns, seconds: 30, run: 1 });

// Without it the arm would ask whatever `spec-lang` is installed.
if (!process.env.SPEC_LANG) throw new Error("SPEC_LANG names no binary: bin/check trials, which does");

test("every task has an answer in spec-lang that is correct in one turn", () => {
  for (const name of taskNames()) {
    const task = readTask(name);
    const text = fence(`${task.module}.slg`, known(`${name}.slg`));
    const r = trial(task, "spec-lang", asked(fake(`slg-${name}`, [{ text, usage: { input: 10, output: 5 } }])));
    expect([name, r.result, r.hidden.failed]).toEqual([name, "correct", []]);
    expect(r.tokens).toEqual({ input: 10, output: 5 });
  }
});

test("a hidden check sees what the author's own checks do not, in spec-lang too", () => {
  const late = known("loans.slg").replace("it.due < now()", "it.due <= now()");
  const r = trial(readTask("loans"), "spec-lang", asked(fake("slg-late", [{ text: fence("loans.slg", late) }])));
  expect([r.result, r.hidden.failed]).toEqual(["wrong", ["the_last_day_is_in_time"]]);
});

test("a program without a check is not done, and one that does not check says where", () => {
  const answers = [{ text: fence("sums.slg", "fn a() -> Int = 1;\n") }, { text: fence("sums.slg", 'fn a() -> Int = "1";\n') }];
  const r = trial(readTask("sums"), "spec-lang", asked(fake("slg-red", answers), 2));
  expect(r.result).toBe("never green");
  expect(r.turns[0]?.report).toContain("write tests and laws");
  expect(r.turns[1]?.report).toContain("sums.slg:1:");
});

// The types of known/*.ts are checked with the scripts, so here only the hidden checks run.
test("every task has an answer in TypeScript that passes its hidden checks", () => {
  for (const name of taskNames()) {
    const task = readTask(name);
    const at = mkdtempSync(join(dir, `${name}-`));
    writeFileSync(join(at, `${task.module}.ts`), known(`${name}.ts`));
    expect([name, ARMS.typescript?.hidden(at, task)]).toEqual([name, { passed: Object.keys(task.hidden), failed: [] }]);
  }
});

test("a program that its author finds good and the hidden checks do not is wrong, and says which", () => {
  const late = known("loans.ts").replace("loan.due < now()", "loan.due <= now()");
  const text = fence("loans.ts", late) + fence("loans.test.ts", TESTED);
  const r = trial(readTask("loans"), "typescript", asked(fake("late", [{ text }])));
  expect([r.result, r.hidden.failed, r.tokens]).toEqual(["wrong", ["the_last_day_is_in_time"], null]);
  expect(line(r)).toBe("loans    typescript run 1: wrong, 1 turns, tokens not counted, 4 of 5 hidden checks");
});

test("what is red comes back to the author, whose next answer needs only the files that change", () => {
  const usage = { input: 100, output: 20 };
  const answers = [
    { text: "I would begin with a plan.", usage },
    { text: fence("poll.ts", known("poll.ts").replace("return OPTIONS", "return OPTION")) + fence("poll.test.ts", TESTED), usage },
    { text: fence("poll.ts", known("poll.ts")), usage },
  ];
  const r = trial(readTask("poll"), "typescript", asked(fake("mends", answers), 5));
  expect(r.turns.map((t) => [t.green, t.files])).toEqual([
    [false, []],
    [false, ["poll.ts", "poll.test.ts"]],
    [true, ["poll.ts"]],
  ]);
  expect(r.turns[0]?.report).toContain("no file `poll.ts`");
  expect(r.turns[1]?.report).toContain("OPTION");
  expect([r.result, r.tokens]).toEqual(["correct", { input: 300, output: 60 }]);
  expect(Object.keys(r.program)).toEqual(["poll.ts", "poll.test.ts"]);
});

test("an author who is never done has a last turn, and nobody asks the hidden checks", () => {
  const r = trial(readTask("sums"), "typescript", asked(fake("never", [{ text: fence("sums.ts", known("sums.ts")) }]), 2));
  expect([r.result, r.turns.length, r.hidden.passed]).toEqual(["never green", 2, []]);
  expect(r.turns[1]?.report).toContain("write tests");
});

test("a model that breaks ends the trial, and is no result", () => {
  expect(() => trial(readTask("sums"), "typescript", asked("echo no >&2; exit 3"))).toThrow("the model ended with 3: no");
});

test("both arms are asked the same, each in its own words", () => {
  const task: Task = {
    name: "t",
    module: "m",
    says: ["Says."],
    calls: { put: { takes: { key: "Text", n: "Int" } }, all: { takes: {}, gives: "Int" } },
    hidden: {
      one: [
        { call: "put", with: ["{a}", 1] },
        { after: "15min" },
        { call: "put", with: ["b", 2], fails: "Full" },
        { call: "all", with: [], gives: 1 },
      ],
    },
  };
  expect(inSpecLang(task)).toBe(
    'use m;\n\ntest one = {\n  m.put("\\{a}", n: 1);\n  clock.advance(15min);\n  m.put("b", n: 2) -> fail Full;\n  m.all() -> 1;\n}\n',
  );
  const ts = inTypeScript(task);
  for (const said of ['it.put("{a}", 1)', "advance(900000)", 'refuses(() => it.put("b", 2), "Full")', "gives(() => it.all(), 1)"]) {
    expect(ts).toContain(said);
  }
  const [slg, typescript] = ["spec-lang", "typescript"].map((name) => ARMS[name]).filter((arm) => arm !== undefined);
  expect(slg?.signature("put", task.calls.put ?? { takes: {} })).toBe("put(key: Text, n: Int)");
  expect(typescript?.signature("all", task.calls.all ?? { takes: {} })).toBe("all(): number");
  if (slg && typescript) {
    expect(prompt(task, slg)).toContain("# Language card");
    // Nobody tells the author that there is a check of this name.
    for (const arm of [slg, typescript]) expect(prompt(readTask("loans"), arm)).not.toContain("the_last_day_is_in_time");
  }
});

test("files are read out of fences that say their path, and none leaves the directory", () => {
  const text =
    "```slg a/b.slg\nfn x() -> Int = 1;\n```\n```slg\nno path\n```\n```slg ../out.slg\n```\n```ts c.ts\n```\n```slg /etc/x.slg\n```\n";
  expect(files(text, "slg")).toEqual({ "a/b.slg": "fn x() -> Int = 1;\n" });
});

test("an answer is a text, or a text with the tokens that the command counted", () => {
  expect(read("hello {")).toEqual({ text: "hello {", usage: null });
  expect(read('{"text":"a","usage":{"input":3,"output":4}}')).toEqual({ text: "a", usage: { input: 3, output: 4 } });
  expect(read('{"text":"a","usage":{"input":3}}').usage).toBeNull();
  expect(milliseconds("14d")).toBe(1_209_600_000);
  expect(() => milliseconds("2 weeks")).toThrow();
});
