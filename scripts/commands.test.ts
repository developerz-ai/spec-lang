// Every command of the repository says in one line what it is, and answers --help without doing anything.
import { describe, expect, it } from "bun:test";
import { readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { matching } from "./gate/inputs.ts";
import { ROOT, treeFiles } from "./lib/files.ts";

const files = matching(["bin/*", "src/bin/*", "pocs/*/bin/*", "editors/bin/*", "play/bin/*", "site/bin/*"], treeFiles());

describe("every command", () => {
  it("starts with one line that says what it is, for bin/help", () => {
    expect(files.length).toBeGreaterThan(20);
    for (const file of files) {
      const [, first = ""] = readFileSync(join(ROOT, file), "utf8").split("\n");
      expect(`${file}: ${/^# [A-Z].{20,}/.test(first)}`).toBe(`${file}: true`);
      expect(`${file}: ${(statSync(join(ROOT, file)).mode & 0o111) !== 0}`).toBe(`${file}: true`);
    }
  });

  it("answers --help", async () => {
    const answers = files.map(async (file) => {
      const child = Bun.spawn([join(ROOT, file), "--help"], { cwd: ROOT, stdin: "ignore", stdout: "pipe", stderr: "pipe" });
      const [out, code] = [await new Response(child.stdout).text(), await child.exited];
      return `${file}: ${code} ${out.length > 40 ? "help" : JSON.stringify(out)}`;
    });
    expect(await Promise.all(answers)).toEqual(files.map((f) => `${f}: 0 help`));
  }, 60_000);

  it.each([
    ["src/bin/corpus f02-sums --target mixed", "none of them has a kills.txt"],
    ["src/bin/corpus f02-sums --shard 2/2", "part 2/2 of 1 is empty"],
    ["src/bin/same itself corpus/f02-sums --shard 2/2", "part 2/2 of 1 programs is empty"],
    ["bun scripts/docs/fences.ts docs/STABILITY.md", "there were no slg fences"],
    ["bun scripts/docs/whole.ts CONTRIBUTING.md", "there were no programs of a README"],
    ["bun scripts/printed/run.ts ts ruby --only no-such-fault", 'there were no faults with "no-such-fault" in the name'],
  ])("is red when nothing is left to ask: %s", (command, why) => {
    const { exitCode, stderr } = Bun.spawnSync(command.split(" "), { cwd: ROOT });
    expect(stderr.toString()).toContain("nothing asked");
    expect(stderr.toString()).toContain(why);
    expect(exitCode).toBeGreaterThan(0);
  });
});
