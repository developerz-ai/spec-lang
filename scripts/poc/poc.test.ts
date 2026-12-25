import { afterAll, describe, expect, it } from "bun:test";
import { chmodSync, existsSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { ROOT } from "../lib/files.ts";
import { pocs, readPoc } from "../lib/pocs.ts";
import { renamed, write } from "./new.ts";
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
    expect(readdirSync(to).sort()).toEqual(["CLAUDE.md", "README.md", "bin", "findings.md", "gen", "poc.json", "src", "vectors"]);
    expect(readdirSync(join(to, "bin")).sort()).toEqual(["check", "regen", "two-words"]);
    expect(readFileSync(join(to, "src/two_words/divisor.slg"), "utf8")).toStartWith("// two_words.divisor:");
    const app = readFileSync(join(to, "src/apps/rust.slg"), "utf8");
    expect(app).toContain("use two_words.divisor;");
    expect(app).toContain('@bin("two-words")');
    expect(app).toContain("app TwoWordsRust(");
    expect(readPoc(to).programs.rust).toBe("gen/rust/target/release/two-words");
    expect(readCases(to).length).toBeGreaterThan(0);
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
