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
    expect(tidy(target).freed).toBeGreaterThanOrEqual(10_000);
    expect(old.filter((p) => existsSync(p))).toEqual([]);
    expect(kept.filter((p) => !existsSync(p))).toEqual([]);
    expect(tidy(target)).toEqual({ freed: 0, busy: [] });
    expect(tidy(join(target, "none"))).toEqual({ freed: 0, busy: [] });
  });

  it("is left as it is while cargo builds there, and another beside it is not", async () => {
    const [held, free] = ["held", "free"].map((profile) => {
      const unit = join(target, "two", profile, "build/spec-lang-ir");
      for (const [i, name] of ["old", "new"].entries()) {
        mkdirSync(join(unit, name), { recursive: true });
        const at = new Date(Date.now() - (400 - i * 100) * 60_000);
        writeFileSync(join(unit, name, "lib.rlib"), "x".repeat(5000));
        utimesSync(join(unit, name, "lib.rlib"), at, at);
      }
      return join(target, "two", profile);
    }) as [string, string];
    const there = (dir: string) => ["old", "new"].map((name) => existsSync(join(dir, "build/spec-lang-ir", name)));
    // While cargo 1.100 builds, it has a share in the first and the others for itself: each alone is enough.
    for (const [name, how] of [
      [".cargo-lock", "--shared"],
      [".cargo-build-lock", "--exclusive"],
      [".cargo-artifact-lock", "--exclusive"],
    ] as const) {
      const lock = ["flock", how, "--no-fork", join(held, name), "sh", "-c", "echo building; exec sleep 60"];
      const cargo = Bun.spawn(lock, { stdout: "pipe" });
      await cargo.stdout.getReader().read();
      expect([name, tidy(join(target, "two")).busy, there(held), there(free)]).toEqual([name, [held], [true, true], [false, true]]);
      cargo.kill();
      await cargo.exited;
    }
    expect(tidy(join(target, "two")).busy).toEqual([]);
    expect(there(held)).toEqual([false, true]);
  });
});
