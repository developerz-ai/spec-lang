import { afterAll, describe, expect, it } from "bun:test";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { ROOT } from "../lib/files.ts";
import type { Ran } from "./process.ts";
import { LOT, READERS, readerKey, typeErrors } from "./strict.ts";

const named = (...names: string[]) => names.map((name) => ({ name, path: `src/${name}` }));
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
    READERS.ts?.({ project, programs: named("a", "b", "c"), spec: "", warnings }, async (command, cwd) => {
      if (command.includes("tsc")) return tsc;
      return command.includes("biome") ? biome(cwd.slice(project.length + 1), command) : ran(0);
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

  it("checks the types of many programs in lots, one after the other, and leaves none out", async () => {
    const names = Array.from({ length: 2 * LOT + 1 }, (_, i) => `p${i}`);
    mkdirSync(join(project, "p0"));
    for (const f of ["package.json", "bun.lock"]) writeFileSync(join(project, "p0", f), "{}");
    const lots: string[][] = [];
    let running = 0;
    const said = await READERS.ts?.({ project, programs: named(...names), spec: "", warnings: true }, async (command) => {
      if (!command.includes("tsc")) return ran(0);
      expect(++running).toBe(1);
      const { include } = JSON.parse(readFileSync(join(project, "tsconfig.json"), "utf8"));
      const lot = include.filter((i: string) => i.includes("/src/")).map((i: string) => i.split("/")[0]);
      lots.push(lot);
      await Bun.sleep(1);
      running--;
      return ran(2, `${lot.at(-1)}/src/m.ts(1,1): error TS1: bad\n`);
    });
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
    const said = await READERS.ruby?.({ project, programs: named("a", "b"), spec: "", warnings: false }, async (command, cwd) => {
      asked.push(command);
      return cwd.endsWith("/b") ? ran(0, "Syntax OK\n", "m.rb:3: warning: unused\n") : ran(0, "Syntax OK\n");
    });
    expect(asked.map((command) => command.at(-1))).toEqual(["m.rb", "m.rb"]);
    expect(Object.fromEntries(said ?? [])).toEqual({ b: ["m.rb:3: warning: unused"] });
  });

  describe("of Rust", () => {
    const message = (id: string, level: string, rendered: string) =>
      JSON.stringify({ reason: "compiler-message", package_id: `path+file:///x/${id}`, message: { level, rendered } });

    it("asks once for all programs of a batch, and gives each what is said of it, once", async () => {
      writeFileSync(join(project, "Cargo.toml"), "[workspace]\n");
      const asked: string[][] = [];
      const twice = message("b#program-b@0.1.0", "error", "error: unused braces\n --> b/src/m.rs:3\n");
      const others = [message("rt#spec-rt@0.1.0", "warning", "warning: old\n"), "Compiling"];
      const said = await READERS.rust?.({ project, programs: named("a", "b"), spec: "", warnings: false }, async (command) => {
        asked.push(command);
        return ran(101, [twice, ...others, twice].join("\n"));
      });
      rmSync(join(project, "Cargo.toml"));
      expect(asked).toHaveLength(1);
      expect(asked[0]?.slice(asked[0].indexOf("-p"), asked[0].indexOf("--"))).toEqual(["-p", "program-a", "-p", "program-b"]);
      expect(Object.fromEntries(said ?? [])).toEqual({ b: ["error: unused braces", " --> b/src/m.rs:3"] });
    });

    it("asks each app where it stands, and does not take a clippy that fails for one that agrees", async () => {
      const read = (answer: Ran) => {
        const where: string[] = [];
        const said = READERS.rust?.({ project, programs: named("a", "b"), spec: "", warnings: false }, async (_, cwd) => {
          where.push(cwd.slice(project.length + 1));
          return cwd.endsWith("/b") ? answer : ran(0);
        });
        return { where, said };
      };
      const { where, said } = read(ran(101, message("b#app@0.1.0", "error", "error: unused\n")));
      expect(Object.fromEntries((await said) ?? [])).toEqual({ b: ["error: unused"] });
      expect(where).toEqual(["a", "b"]);
      await expect(read(ran(101, "", "error: no such command: `clippy`\n")).said).rejects.toThrow("no such command");
    });
  });

  it("prints a program of a C++ batch alone for its layout, and not an app, which has it", async () => {
    const cpp = join(project, "cpp");
    for (const name of ["app", "laid-out/a", "laid-out/b"]) {
      mkdirSync(join(cpp, name, "build"), { recursive: true });
      for (const f of ["m.cpp", "notes.md", "build/moc.cpp"]) writeFileSync(join(cpp, name, f), "");
    }
    writeFileSync(join(cpp, "app/.clang-format"), "");
    const asked: string[] = [];
    const said = await READERS.cpp?.(
      { project: cpp, programs: named("a", "b", "app"), spec: "slg", warnings: false },
      async (command, cwd) => {
        if (command[0] === "slg") expect(cwd).toBe(ROOT);
        asked.push(command[0] === "slg" ? `slg ${command[2]}` : `${command.at(-1)} ${cwd.slice(cpp.length + 1)}`);
        if (command.includes("src/a")) return ran(1, "", "the formatter changed 1 word into 4\n");
        return cwd.endsWith("app") ? ran(1, "", "m.cpp:1:1: error: code should be clang-formatted\n") : ran(0);
      },
    );
    expect(asked.sort()).toEqual(["m.cpp app", "m.cpp laid-out/b", "slg src/a", "slg src/b"]);
    expect(Object.fromEntries(said ?? [])).toEqual({
      a: ["the formatter changed 1 word into 4"],
      app: ["m.cpp:1:1: error: code should be clang-formatted"],
    });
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
    expect(readerKey("lir")).toBe("");
  });
});
