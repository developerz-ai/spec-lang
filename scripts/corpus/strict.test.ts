import { afterAll, describe, expect, it } from "bun:test";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import type { Ran } from "./process.ts";
import { LOT, READERS, readerKey, typeErrors } from "./strict.ts";

const ran = (code: number, out = "", err = ""): Ran => ({ code, out, err, cost: { wall: 0, cpu: 0 } });

describe("a strict reader", () => {
  const project = mkdtempSync(join(tmpdir(), "strict-"));
  afterAll(() => rmSync(project, { recursive: true }));
  for (const name of ["a", "b", "c"]) {
    mkdirSync(join(project, name));
    for (const f of ["package.json", "bun.lock"]) writeFileSync(join(project, name, f), "{}");
  }
  /** What the reader of TypeScript says when its tools answer like this. */
  const read = (tsc: Ran, biome: (program: string, command: string[]) => Ran, warnings = true) =>
    READERS.ts?.(
      project,
      ["a", "b", "c"],
      async (command, cwd) => {
        if (command.includes("tsc")) return tsc;
        return command.includes("biome") ? biome(cwd.slice(project.length + 1), command) : ran(0);
      },
      warnings,
    );

  it("gives each program its own errors, of both tools", async () => {
    const tsc = ran(2, "b/src/m.ts(3,5): error TS2322: no\nc/test/x.ts(1,1): error TS1: bad\n");
    const said = await read(tsc, (p) => (p === "b" ? ran(1, "", "unused\n") : ran(0, "Checked 3 files")));
    expect(Object.fromEntries(said ?? [])).toEqual({
      b: ["src/m.ts(3,5): error TS2322: no", "unused"],
      c: ["test/x.ts(1,1): error TS1: bad"],
    });
    expect(JSON.parse(readFileSync(join(project, "tsconfig.json"), "utf8")).include).toHaveLength(6);
  });

  it("checks the types of many programs in lots, one after the other, and leaves none out", async () => {
    const names = Array.from({ length: 2 * LOT + 1 }, (_, i) => `p${i}`);
    mkdirSync(join(project, "p0"));
    for (const f of ["package.json", "bun.lock"]) writeFileSync(join(project, "p0", f), "{}");
    const lots: string[][] = [];
    let running = 0;
    const said = await READERS.ts?.(
      project,
      names,
      async (command) => {
        if (!command.includes("tsc")) return ran(0);
        expect(++running).toBe(1);
        const { include } = JSON.parse(readFileSync(join(project, "tsconfig.json"), "utf8"));
        const lot = include.filter((i: string) => i.includes("/src/")).map((i: string) => i.split("/")[0]);
        lots.push(lot);
        await Bun.sleep(1);
        running--;
        return ran(2, `${lot.at(-1)}/src/m.ts(1,1): error TS1: bad\n`);
      },
      true,
    );
    expect(lots.map((l) => l.length)).toEqual([LOT, LOT, 1]);
    expect(lots.flat()).toEqual(names);
    expect([...(said?.keys() ?? [])]).toEqual(lots.map((l) => l.at(-1) ?? ""));
  });

  it("lets the linter's warnings pass where a printed gate does", async () => {
    const warned = (_: string, command: string[]) => ran(command.includes("--error-on-warnings") ? 1 : 0, "", "unused\n");
    expect((await read(ran(0), warned))?.size).toBe(3);
    expect((await read(ran(0), warned, false))?.size).toBe(0);
  });

  it("takes a warning of ruby for an error, of the program that has it", async () => {
    for (const name of ["a", "b"]) for (const f of ["m.rb", "notes.md"]) writeFileSync(join(project, name, f), "");
    const asked: string[][] = [];
    const said = await READERS.ruby?.(
      project,
      ["a", "b"],
      async (command, cwd) => {
        asked.push(command);
        return cwd.endsWith("/b") ? ran(0, "Syntax OK\n", "m.rb:3: warning: unused\n") : ran(0, "Syntax OK\n");
      },
      false,
    );
    expect(asked.map((command) => command.at(-1))).toEqual(["m.rb", "m.rb"]);
    expect(Object.fromEntries(said ?? [])).toEqual({ b: ["m.rb:3: warning: unused"] });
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
    expect(readerKey("cpp")).toBe("");
  });
});
