// What the gate says to the one who runs it: why a leg runs, how far it is, how to repeat a failure.
import { afterAll, describe, expect, it } from "bun:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { again } from "./again.ts";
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

  it("is the program on its target, when the judge disagrees", () => {
    expect(again("corpus-cpp", "x", "\nf02-sums, cpp:\n  a.b: engine pass, cpp fail\n")).toBe("src/bin/corpus f02-sums --target cpp");
    expect(again("corpus-cpp", "x", "\nf02-sums, lir:\n  a.b\n")).toBe("src/bin/corpus f02-sums");
  });

  it("else the command, or the leg when the command needs the gate's environment", () => {
    expect(again("todo-app-apps", "pocs/todo-app/bin/check apps", "oh no")).toBe("pocs/todo-app/bin/check apps");
    expect(again("slg-fmt", '"$(bin/toolchain)" fmt', "oh no")).toBe("bin/check slg-fmt");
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
