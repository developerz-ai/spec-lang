import { describe, expect, it } from "bun:test";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { LEGS, type Leg } from "./legs.ts";
import { run } from "./run.ts";
import { Scratch } from "./scratch.ts";

describe("the temporary folder of a leg", () => {
  it("is empty when the leg is green: what is left in it makes the leg red, by name", async () => {
    const scratch = new Scratch();
    const said = async (command: string) => {
      const item = { name: "leaves", legs: [LEGS[0] as Leg], run: [command] };
      const { failed, log } = await run(item, process.env, scratch, false);
      return [failed, readFileSync(log, "utf8").split("\n").slice(1).join("\n")];
    };
    expect(await said('d=$(mktemp -d) && rmdir "$d"')).toEqual([undefined, ""]);
    const [failed, log] = await said('mkdir "$TMPDIR"/{b,a,c,d,e,f}');
    expect([failed, log]).toEqual([
      expect.stringContaining("$TMPDIR"),
      expect.stringMatching(/^left behind in \$TMPDIR: a, b, c, d, e, and 1 more\n/),
    ]);
    // A command that is red says why itself.
    const red = 'mkdir "$TMPDIR/x" && false';
    expect(await said(red)).toEqual([red, ""]);
    expect(readdirSync(scratch.dir)).toEqual([]);
    scratch.close(); // a test has no exit of its own
  });

  it("goes with the gate, also when that is ended", async () => {
    const script = `const { Scratch } = await import(${JSON.stringify(join(import.meta.dir, "scratch.ts"))});
      console.log(new Scratch().of("x")); await Bun.sleep(60_000);`;
    const child = Bun.spawn([process.execPath, "-e", script], { stdout: "pipe" });
    const { value } = await child.stdout.getReader().read();
    const dir = new TextDecoder().decode(value).trim();
    expect(existsSync(dir)).toBe(true);
    child.kill("SIGTERM");
    expect([await child.exited, existsSync(join(dir, ".."))]).toEqual([143, false]);
  });
});
