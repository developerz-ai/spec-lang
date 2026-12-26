// What the gate says to the one who runs it: why a leg runs, how far it is, how to repeat a failure.
import { afterAll, describe, expect, it } from "bun:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { again, failures, gateOf, triedTwice } from "./again.ts";
import { annotation, placeIn } from "./annotation.ts";
import { each } from "./each.ts";
import { lastLine, Progress } from "./progress.ts";
import { lastGreen, noteGreen, why } from "./verdicts.ts";

const dir = mkdtempSync(join(tmpdir(), "says-"));
afterAll(() => rmSync(dir, { recursive: true }));

describe("why a leg runs", () => {
  it("names what changed, came or went since it was last green", () => {
    expect(lastGreen("a", dir)).toBeUndefined();
    noteGreen("a", { files: { "a.rs": "1", "b.rs": "1", "c.rs": "1" }, ms: 5 }, dir);
    const last = lastGreen("a", dir);
    expect(why(undefined, {})).toBe("never green here");
    expect(why(last, { "a.rs": "2", "b.rs": "1", "c.rs": "1" })).toBe("a.rs");
    expect(why(last, { "a.rs": "1", "d.rs": "1" })).toBe("b.rs, c.rs and 1 more");
    expect(why(last, { "a.rs": "1", "b.rs": "1", "c.rs": "1" })).toContain("commands changed");
  });
});

describe("the command that repeats a failure", () => {
  it("is the test, when a test failed", () => {
    const log = "        PASS [   0.004s] (1/9) spec-lang-ir ok\n        FAIL [   0.101s] ( 3/9) spec-lang-emit-ts::print a_name\n";
    expect(again("rust-printers", "cd src && cargo nextest run", log)).toBe("bin/test emit-ts a_name");
    expect(again("rust-language", "x", "  SIGABRT [ 1.0s] (9/9) spec-lang-ir lower::tests::deep\n")).toBe("bin/test ir lower::tests::deep");
  });

  it("is the test that stayed red, when nextest tried each a second time", () => {
    const [first, last] = ["spec-lang-emit-cpp::values a_text", "spec-lang-ident::closure planted"];
    const log = [
      `  TRY 1 FAIL [  32.243s] (───────) ${first}`,
      "    test a_text ... FAILED",
      `  TRY 1 FAIL [   0.013s] (───────) ${last}`,
      `  TRY 2 PASS [  64.398s] (163/168) ${first}`,
      `  TRY 2 FAIL [   0.011s] (164/168) ${last}`,
      "     Summary [ 250.806s] 168 tests run: 167 passed (6 slow, 1 flaky), 1 failed, 0 skipped",
      `   FLAKY 2/2 [  64.398s] (163/168) ${first}`,
      `  TRY 2 FAIL [   0.011s] (164/168) ${last}`,
    ].join("\n");
    expect(failures(log)).toEqual(["ident::closure planted"]);
    expect(triedTwice(log)).toEqual(["emit-cpp::values a_text (FAIL after 32.243s)"]);
    expect(triedTwice(log.replace("TRY 1 FAIL", "TRY 1 TIMEOUT"))).toEqual(["emit-cpp::values a_text (TIMEOUT after 32.243s)"]);
    expect(again("rust-ir", "x", log)).toBe("bin/test ident planted");
  });

  it("is the program on its target, when the judge disagrees", () => {
    expect(again("corpus-cpp", "x", "\nf02-sums, cpp:\n  a.b: engine pass, cpp fail\n")).toBe("src/bin/corpus f02-sums --target cpp");
    expect(again("corpus-cpp", "x", "\nf02-sums, lir:\n  a.b\n")).toBe("src/bin/corpus f02-sums");
    const log = "\nnum-time: the engine is not as the program says\n  warning[W-LINT-UNUSED-DECL]\n";
    expect([again("corpus-ruby", "x", log), failures(log)]).toEqual(["src/bin/corpus num-time", ["num-time on the engine"]]);
    const row = "\nnum-time: the index is not as the program says\n  src/corpus/README.md: no row\n";
    expect([again("corpus-ruby", "x", row), failures(row)]).toEqual(["src/bin/corpus --index num-time", ["num-time on the index"]]);
  });

  it("else the command, or the leg when the command needs the gate's environment", () => {
    expect(again("todo-app-apps", "pocs/todo-app/bin/check apps", "oh no")).toBe("pocs/todo-app/bin/check apps");
    expect(again("slg-fmt", '"$(bin/toolchain)" fmt', "oh no")).toBe("bin/check slg-fmt");
  });

  it("of a job of CI is its legs, or what the job is about", () => {
    expect(["scope", "toolchain", "rust-ir docs"].map(gateOf)).toEqual(["bin/check", "bin/toolchain", "bin/check rust-ir docs"]);
  });
});

describe("each", () => {
  it("works through all, so many at once, in their order", async () => {
    const [seen, most]: [number[], number[]] = [[], [0]];
    let now = 0;
    await each([1, 2, 3, 4, 5], 2, async (n) => {
      seen.push(n);
      most.push(++now);
      await Bun.sleep(5);
      now--;
      return "go on";
    });
    expect([seen, Math.max(...most)]).toEqual([[1, 2, 3, 4, 5], 2]);
  });

  it("starts no other when one says so, and waits for what runs", async () => {
    const ended: string[] = [];
    await each(["slow", "last", "never"], 2, async (name) => {
      await Bun.sleep(name === "slow" ? 20 : 1);
      ended.push(name);
      return name === "last" ? "no more" : "go on";
    });
    expect(ended).toEqual(["last", "slow"]);
  });

  it("returns when one says that is enough, starts no other, and does not wait for what runs", async () => {
    const seen: string[] = [];
    const started = performance.now();
    await each(["slow", "red", "never"], 2, async (name) => {
      seen.push(name);
      if (name === "red") return "enough";
      await Bun.sleep(3000);
      return "go on";
    });
    expect(seen).toEqual(["slow", "red"]);
    expect(performance.now() - started).toBeLessThan(2000);
  });
});

describe("a red leg on GitHub", () => {
  const isThere = (file: string) => ["src/crates/ir/src/a.rs", "libs/web/web.slg"].includes(file);

  it("is shown at the first place its log names that is a file of the repository", () => {
    const rust = "error[E0308]: mismatched types\n   --> /rustc/x/core.rs:9:9\n   --> crates/ir/src/a.rs:12:5\n";
    expect(placeIn(rust, isThere)).toBe("file=src/crates/ir/src/a.rs,line=12,col=5,");
    expect(placeIn("thread 'x' panicked at crates/ir/src/a.rs:7:1:\n", isThere)).toBe("file=src/crates/ir/src/a.rs,line=7,col=1,");
    expect(placeIn("libs/web/web.slg:3: a link", isThere)).toBe("file=libs/web/web.slg,line=3,");
    expect(placeIn("at 12:30:01 nothing", isThere)).toBe("");
  });

  it("says what failed and the command that repeats it, in one line", () => {
    const red = [{ leg: { name: "rust-ir" }, failed: ["ir a", "ir b"] }];
    expect(annotation(red, "bin/test ir a", "")).toBe("::error title=rust-ir is red::ir a%0Air b%0Aagain: bin/test ir a");
    const many = [{ leg: { name: "x" }, failed: ["1", "2", "3", "4", "5", "6", "7"] }];
    expect(annotation(many, "y", "")).toBe("::error title=x is red::1%0A2%0A3%0A4%0A5%0Aand 2 more%0Aagain: y");
  });
});

describe("progress", () => {
  const log = join(dir, "log");

  it("is how many legs are done, and of each that runs the time and the last line", () => {
    writeFileSync(log, "one\n\x1b[1mtwo\x1b[0m\n\n");
    expect(lastLine(log)).toBe("two");
    expect(lastLine(join(dir, "none"))).toBe("");
    const p = new Progress(3, true, false);
    const at = performance.now();
    p.start("a", log, 40_000);
    p.start("b", join(dir, "none"));
    expect(p.line(at + 5_000)).toMatch(/^\[0\/3\] a 5s of about 40s: two · b 5s: $/);
  });
});
