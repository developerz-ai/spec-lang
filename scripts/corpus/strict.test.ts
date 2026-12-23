import { afterAll, describe, expect, it } from "bun:test";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import type { Ran } from "./process.ts";
import { READERS, readerKey, typeErrors } from "./strict.ts";

const ran = (code: number, out = "", err = ""): Ran => ({ code, out, err, cost: { wall: 0, cpu: 0 } });

describe("a strict reader", () => {
  const project = mkdtempSync(join(tmpdir(), "strict-"));
  afterAll(() => rmSync(project, { recursive: true }));
  for (const name of ["a", "b", "c"]) {
    mkdirSync(join(project, name));
    for (const f of ["package.json", "bun.lock"]) writeFileSync(join(project, name, f), "{}");
  }
  /** What the reader of TypeScript says when its tools answer like this. */
  const read = (tsc: Ran, biome: (program: string) => Ran) =>
    READERS.ts?.(project, ["a", "b", "c"], async (command, cwd) => {
      if (command.includes("tsc")) return tsc;
      return command.includes("biome") ? biome(cwd.slice(project.length + 1)) : ran(0);
    });

  it("gives each program its own errors, of both tools", async () => {
    const tsc = ran(2, "b/src/m.ts(3,5): error TS2322: no\nc/test/x.ts(1,1): error TS1: bad\n");
    const said = await read(tsc, (p) => (p === "b" ? ran(1, "", "unused\n") : ran(0, "Checked 3 files")));
    expect(Object.fromEntries(said ?? [])).toEqual({
      b: ["src/m.ts(3,5): error TS2322: no", "unused"],
      c: ["test/x.ts(1,1): error TS1: bad"],
    });
    expect(JSON.parse(readFileSync(join(project, "tsconfig.json"), "utf8")).include).toHaveLength(6);
  });

  it("does not take a tool that fails for one that agrees", async () => {
    await expect(read(ran(1, "error TS18003: No inputs were found\n"), () => ran(0))).rejects.toThrow("No inputs");
  });

  it("reads the errors of a type check, and nothing else, as errors", () => {
    expect(typeErrors("a/src/m.ts(3,5): error TS1: x\n  detail\nFound 1 error.\n")).toEqual(
      new Map([["a", ["src/m.ts(3,5): error TS1: x"]]]),
    );
  });

  it("is part of what a result depends on, where a target has one", () => {
    expect(readerKey("ts")).not.toBe("");
    expect(readerKey("ruby")).toBe("");
  });
});
