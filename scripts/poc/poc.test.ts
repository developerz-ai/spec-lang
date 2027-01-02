import { afterAll, describe, expect, it } from "bun:test";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { ROOT } from "../lib/files.ts";
import { pocs, readPoc } from "../lib/pocs.ts";
import { renamed, write } from "./new.ts";
import { forgotten, type Mistake, parts, planted, type Reply, red } from "./planted.ts";
import { parseTranscript } from "./transcript.ts";
import { judge, readCases } from "./vectors.ts";

const dir = mkdtempSync(join(tmpdir(), "poc-"));
afterAll(() => rmSync(dir, { recursive: true }));

const known = (steps: string) => parseTranscript("t", `# from: a book\n# case: one\n${steps}`);

describe("a transcript", () => {
  it("is questions with every byte of their answers", () => {
    const [c] = known('< in\n<j "no newline"\n$ ["add", "a b"]\n> out\n>j "tab\\t"\n! err\n? 3\n$ []\n');
    expect(c?.runs).toEqual([
      { line: 5, args: ["add", "a b"], stdin: "in\nno newline", stdout: "out\ntab\t\n", stderr: "err\n", exit: 3 },
      { line: 10, args: [], stdin: "", stdout: "", stderr: "", exit: 0 },
    ]);
  });

  it("is refused when it says less than it seems to", () => {
    expect(() => parseTranscript("t", '# case: one\n$ ["x"]\n')).toThrow("t:1: no `# from:` line");
    expect(() => parseTranscript("t", '$ ["x"]\n')).toThrow("t:1: a step before");
    expect(() => known("> 1\n")).toThrow("t:3: an answer without a run");
    expect(() => known("")).toThrow("t:2: the case runs nothing");
    expect(() => known("$ [1]\n")).toThrow("JSON array of strings");
    expect(() => known("$ x\n")).toThrow("not JSON");
    expect(() => known("$ []\n? one\n")).toThrow("whole number");
    expect(() => known("$ []\n? 0\n< late\n")).toThrow("standard input without a run");
    expect(() => known("$ []\n~ 0\n")).toThrow("cannot read");
  });
});

describe("the judge of the vectors", () => {
  const program = (body: string) => {
    const path = join(dir, "program");
    writeFileSync(path, `#!/bin/sh\n${body}\n`);
    chmodSync(path, 0o755);
    return path;
  };

  it("passes the right answer, in one folder per case", async () => {
    const [c] = known('< 4\n$ ["x"]\n> x 4\n$ []\n> kept\n? 2\n');
    if (!c) throw new Error("no case");
    const exe = program('if [ $# = 1 ]; then read n; echo "$1 $n"; echo kept > f; else cat f; exit 2; fi');
    expect(await judge(exe, c)).toBeNull();
    expect(await judge(exe, c)).toBeNull();
  });

  it("names the case, the question and the difference otherwise", async () => {
    const [c] = known('$ ["x"]\n> 1\n');
    if (!c) throw new Error("no case");
    expect(await judge(program("echo 2"), c)).toContain('t:3 one: ["x"]\n    stdout want "1\\n"\n    stdout got  "2\\n"');
    expect(await judge(program("echo 1; exit 1"), c)).toContain("exit want 0");
    expect(await judge(program("echo 1; echo no >&2"), c)).toContain('stderr want ""');
  });
});

describe("bin/new-poc", () => {
  it("writes the template under the new name", () => {
    const to = join(dir, "two-words");
    write(to, "two-words");
    expect(readdirSync(to).sort()).toEqual([
      "CLAUDE.md",
      "README.md",
      "bin",
      "findings.md",
      "gen",
      "mistakes",
      "poc.json",
      "src",
      "vectors",
    ]);
    expect(readdirSync(join(to, "bin")).sort()).toEqual(["check", "regen", "two-words"]);
    expect(readFileSync(join(to, "src/two_words/divisor.slg"), "utf8")).toStartWith("// two_words.divisor:");
    const app = readFileSync(join(to, "src/apps/rust.slg"), "utf8");
    expect(app).toContain("use two_words.divisor;");
    expect(app).toContain('@bin("two-words")');
    expect(app).toContain("app TwoWordsRust(");
    expect(readPoc(to).programs.rust).toBe("gen/rust/target/release/two-words");
    expect(readCases(to).length).toBeGreaterThan(0);
    const mistakes: Mistake[] = JSON.parse(readFileSync(join(to, "mistakes/table.json"), "utf8"));
    expect(mistakes[0]?.checks[0]).toBe("two_words.divisor.counted_once");
    for (const m of mistakes) planted(m, readFileSync(join(to, "src", m.file), "utf8"));
  });

  it("leaves other words alone", () => {
    expect(renamed("sampled sample samples", "x")).toBe("sampled x samples");
  });
});

describe("the proofs of concept", () => {
  it("name a program for every backend they print", () => {
    const all = pocs();
    expect(all.length).toBeGreaterThan(0);
    for (const { name, programs } of all) {
      const gen = join(ROOT, "pocs", name, "gen");
      const printed = existsSync(gen) ? readdirSync(gen).filter((b) => existsSync(join(gen, b, "bin/check"))) : [];
      const named = Object.values(programs).flatMap((p) => /^gen\/([^/]+)\//.exec(p)?.[1] ?? []);
      expect(`${name}: ${named.sort()}`).toBe(`${name}: ${printed.sort()}`);
    }
  });
});

describe("a planted mistake", () => {
  const m: Mistake = { name: "off by one", file: "m.slg", from: "< 3", to: "<= 3", checks: ["m.law"] };
  const reply = (
    checks: { check: string; kind?: string; status: string; diagnostic?: number }[] | undefined,
    message = "x is false",
  ): Reply => ({
    result: checks ? { checks } : {},
    diagnostics: [{ message }],
  });

  it("goes in where its text stands once", () => {
    expect(planted(m, "a < 3;")).toBe("a <= 3;");
    expect(() => planted(m, "a < 4;")).toThrow("stands 0 times in m.slg");
    expect(() => planted(m, "a < 3 and b < 3;")).toThrow("stands 2 times in m.slg");
  });

  it("goes into a copy of a POC, of a library or of a program without either", () => {
    const at = (path: string) => parts(join(ROOT, path));
    expect(at("pocs/sheet")).toEqual({
      copied: ["src", "libs"].map((name) => [join(ROOT, "pocs/sheet", name), name]),
      files: "src",
      tested: "src",
    });
    expect(at("libs/science")).toEqual({
      copied: [[join(ROOT, "libs/science"), "libs/science"]],
      files: "libs/science",
      tested: "libs/science/tests",
    });
    const program = "p04-task-lifecycle";
    expect(at(`src/corpus/${program}`)).toEqual({
      copied: [[join(ROOT, "src/corpus", program), program]],
      files: program,
      tested: program,
    });
  });

  it("is seen by a check that is red, or by one row of its table", () => {
    expect(red("m.law", reply([{ check: "m.law", status: "fail", diagnostic: 0 }]))).toBe("x is false");
    const rows = [
      { check: "m.law case[1]", status: "pass" },
      { check: "m.law case[2]", status: "fail", diagnostic: 0 },
      { check: "m.law_of_another", status: "pass" },
    ];
    expect(red("m.law", reply(rows))).toBe("x is false");
    expect(red("m.law", reply([{ check: "m.law", status: "pass" }]))).toBeUndefined();
  });

  it("shows nothing when the check did not run", () => {
    expect(() => red("m.law", reply(undefined, "no such name"))).toThrow("m.law did not run: no such name");
    expect(() => red("m.law", reply([{ check: "m.other", status: "fail", diagnostic: 0 }]))).toThrow("m.law did not run");
    expect(() => red("m.law", reply([{ check: "m.law", status: "blocked" }], "a hole"))).toThrow("m.law is blocked: a hole");
  });

  it("is there for every law and every test with parameters, or a reason says why there is none", () => {
    const all = reply([
      { check: "m.law", kind: "law", status: "pass" },
      { check: "m.late", kind: "law", status: "pass" },
      { check: "m.any", kind: "property", status: "fail" },
      { check: "m.one", kind: "test", status: "pass" },
      { check: "m.table case[1]", kind: "case", status: "pass" },
    ]);
    const rows = [m, { ...m, checks: ["m.one"], law: "late" }];
    expect(forgotten(all, rows, {})).toEqual([expect.stringMatching(/^no mistake shows that m\.any can turn red: name it in a row of /)]);
    expect(forgotten(all, rows, { "m.any": "it is of a library" })).toEqual([]);
    expect(forgotten(all, [...rows, { ...m, checks: ["m.any"] }], { "m.any": "?", "m.gone": "?" })).toEqual([
      "mistakes/unplanted.json speaks of m.any, and a row names it",
      "mistakes/unplanted.json speaks of m.gone, which is no law and no property",
    ]);
    // Two laws of one name: the row shows it of one of them, and nobody knows of which.
    const two = reply([
      { check: "m.late", kind: "law", status: "pass" },
      { check: "other.late", kind: "law", status: "pass" },
    ]);
    const row = (law: string) => [{ ...m, checks: ["m.one"], law }];
    expect(forgotten(two, row("late"), {})).toEqual([
      "mistakes/table.json has the law late, and that is m.late and other.late: say which",
      expect.stringMatching(/^no mistake shows that m\.late /),
      expect.stringMatching(/^no mistake shows that other\.late /),
    ]);
    expect(forgotten(two, row("m.late"), { "other.late": "it is of a library" })).toEqual([]);
    // A program that is none has neither, and the same answer would say that nothing is missing.
    for (const nothing of [reply(undefined, "it is no program"), reply([], "it is no program")])
      expect(forgotten(nothing, rows, {})).toEqual(["no check ran, so nobody knows what is forgotten: it is no program"]);
    expect(forgotten(two, row("gone"), { "m.late": "?", "other.late": "?" })).toEqual([
      "mistakes/table.json has the law gone, and there is none",
    ]);
  });

  it("is named and red when nothing is known of it, and counted", () => {
    const poc = join(dir, "planted");
    mkdirSync(join(poc, "src"), { recursive: true });
    mkdirSync(join(poc, "mistakes"));
    writeFileSync(join(poc, "src/m.slg"), "a < 3;");
    const slg = join(dir, "slg");
    const table = (...mistakes: Partial<Mistake>[]) =>
      writeFileSync(join(poc, "mistakes/table.json"), JSON.stringify(mistakes.map((other) => ({ ...m, ...other }))));
    const green = reply([
      { check: "m.law", kind: "law", status: "pass" },
      { check: "m.one", status: "pass" },
    ]);
    /** `before`: what it answers of the program as it is. */
    const says = (answer: Reply, before = green) => {
      const of = (one: Reply) => `cat <<'END'\n${JSON.stringify(one)}\nEND\n`;
      writeFileSync(slg, `#!/bin/sh\nif grep -rq '<= 3' "$2"; then\n${of(answer)}else\n${of(before)}fi\n`);
      chmodSync(slg, 0o755);
      const env = { ...process.env, SPEC_LANG: slg };
      const run = Bun.spawnSync(["bun", join(ROOT, "scripts/poc/planted.ts")], { cwd: poc, env });
      return { exit: run.exitCode, out: run.stdout.toString(), err: run.stderr.toString() };
    };
    const seen = reply([{ check: "m.law", kind: "law", status: "fail", diagnostic: 0 }]);

    table({}, { name: "gone", from: "< 4" });
    const half = says(seen);
    expect([half.exit, half.err]).toEqual([1, "not seen: gone\n"]);
    expect(half.out).toContain("✗ gone\n    SHOWS NOTHING: its text stands 0 times in m.slg, not once\n");
    expect(half.out).toEndWith("asked: 2 planted mistakes\nseen: 1 of 2\n");

    table({});
    expect(says(seen)).toMatchObject({ exit: 0, err: "" });
    // What is red without the mistake, or does not run, would be red with any.
    const anyway = says(seen, seen);
    expect(anyway).toMatchObject({ exit: 1, err: "not seen: off by one\n" });
    expect(anyway.out).toContain("SHOWS NOTHING: m.law is not green without it either: x is false");
    const blocked = says(seen, reply([{ check: "m.law", kind: "law", status: "blocked" }], "a hole"));
    expect(blocked).toMatchObject({ exit: 1, out: expect.stringContaining("without it either: m.law is blocked: a hole") });
    const none = reply(undefined, "it is no program");
    const refused = says(none, none);
    const unknown = "no check ran, so nobody knows what is forgotten: it is no program\n";
    expect(refused).toMatchObject({ exit: 1, err: `not seen: off by one\n${unknown}` });
    expect(refused.out).toContain("SHOWS NOTHING: m.law did not run: it is no program");
    expect(says(reply([{ check: "m.law", status: "pass" }]))).toMatchObject({ exit: 1, err: "not seen: off by one\n" });
    table({ checks: ["m.one"] });
    const one = { check: "m.one", status: "fail", diagnostic: 0 };
    const law = { check: "m.law", kind: "law", status: "pass" };
    expect(says(reply([one, law]))).toMatchObject({
      exit: 1,
      err: expect.stringMatching(/^no mistake shows that m\.law can turn red: .*\n$/),
    });
    table();
    expect(says(seen).exit).toBe(1);
  });
});
