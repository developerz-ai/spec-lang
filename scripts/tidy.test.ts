import { afterAll, describe, expect, it } from "bun:test";
import { existsSync, mkdirSync, mkdtempSync, rmSync, utimesSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { tidy } from "./tidy.ts";

const target = mkdtempSync(join(tmpdir(), "tidy-"));
afterAll(() => rmSync(target, { recursive: true }));

describe("a build folder", () => {
  it("keeps the newest unit of each product, what is new, and what is not ours", () => {
    const write = (unit: string, file: string, minutesAgo: number) => {
      const path = join(target, "debug", unit, file);
      mkdirSync(join(path, ".."), { recursive: true });
      writeFileSync(path, "x".repeat(5000));
      const at = new Date(Date.now() - minutesAgo * 60_000);
      utimesSync(path, at, at);
      return join(target, "debug", unit);
    };
    const hash = (c: string) => c.repeat(16);
    const old = [
      write(`build/spec-lang-ir/${hash("a")}`, `libir-${hash("a")}.rlib`, 300),
      write("incremental/ir-0123456789abc", "s/x.o", 300),
    ];
    const kept = [
      write(`build/spec-lang-ir/${hash("b")}`, `libir-${hash("b")}.rlib`, 200),
      write(`build/spec-lang-ir/${hash("c")}`, `libir-${hash("c")}.rmeta`, 400), // another product: what clippy reads
      write(`build/spec-lang-ledger/${hash("d")}`, `lock-${hash("d")}`, 20),
      write(`build/spec-lang-ledger/${hash("e")}`, `lock-${hash("e")}`, 10), // both of this hour
      write(`build/syn/${hash("a")}`, "libsyn.rlib", 300),
      write(`build/syn/${hash("b")}`, "libsyn.rlib", 200),
      write("incremental/ir-abcdefghijklm", "s/x.o", 200),
      write("incremental/ir_tests-0123456789abc", "s/x.o", 300),
    ];
    expect(tidy(target)).toBeGreaterThanOrEqual(10_000);
    expect(old.filter((p) => existsSync(p))).toEqual([]);
    expect(kept.filter((p) => !existsSync(p))).toEqual([]);
    expect(tidy(target)).toBe(0);
    expect(tidy(join(target, "none"))).toBe(0);
  });
});
