import { afterAll, describe, expect, it } from "bun:test";
import { cpSync, existsSync, mkdirSync, mkdtempSync, rmSync, utimesSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { ROOT } from "./lib/files.ts";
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

  it("loses what tests left there and have not used since, and the old units of what they built themselves", () => {
    const own = join(target, "three");
    const write = (file: string, minutesAgo: number) => {
      mkdirSync(join(own, "tmp", file, ".."), { recursive: true });
      writeFileSync(join(own, "tmp", file), "x".repeat(5000));
      const at = new Date(Date.now() - minutesAgo * 60_000);
      utimesSync(join(own, "tmp", file), at, at);
      return join(own, "tmp", file);
    };
    const unit = "builds/one/target/debug/build/spec-lang-ir";
    const old = [write("edit-a/m.slg", 300), write(`${unit}/a/lib.rlib`, 300)];
    const kept = [write("edit-b/m.slg", 5), write(`${unit}/b/lib.rlib`, 5)];
    expect(tidy(own, { dryRun: true }).freed).toBeGreaterThanOrEqual(10_000);
    expect([...old, ...kept].filter((p) => !existsSync(p))).toEqual([]);
    tidy(own);
    expect([old.filter((p) => existsSync(p)), kept.filter((p) => !existsSync(p))]).toEqual([[], []]);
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

describe("bin/tidy", () => {
  const home = join(target, "home");
  const write = (file: string, text = "x".repeat(6e6)) => {
    mkdirSync(join(home, file, ".."), { recursive: true });
    writeFileSync(join(home, file), text);
    return join(home, file);
  };
  const run = (...args: string[]) => {
    const env = { ...process.env, SPEC_LANG_CACHE: join(home, "cache") };
    const r = Bun.spawnSync(["bun", join(home, "scripts/tidy.ts"), ...args], { cwd: home, env });
    return { code: r.exitCode, out: r.stdout.toString() + r.stderr.toString() };
  };

  it("says what is held, and with --all frees what was built and nothing else", () => {
    for (const file of ["scripts/tidy.ts", "scripts/lib"]) cpSync(join(ROOT, file), join(home, file), { recursive: true });
    write(".gitignore", "tmp/\ntarget/\nnode_modules/\ndist/\n.env\ncache/\n");
    Bun.spawnSync(["git", "init", "-q", home]);
    const built = [
      write("src/target/debug/build/syn/a/lib.rlib"),
      write("editors/node_modules/x/index.js"),
      write("pocs/a/gen/bun/dist/x"),
      write("cache/v1/results/x"),
    ];
    // Named as something built, but git knows it; ignored, but nothing that a build made; and what else lies beside the results.
    const own = [write("libs/build/x.slg"), write(".env"), write("tmp/notes.md"), write("tmp/node_modules/x"), write("cache/mine")];
    expect(run("--all", "--minutes", "3").code).toBe(2);
    const said = run("--all", "--dry-run").out;
    for (const what of ["src/target", "**/node_modules", "pocs/*/{gen,out}, what the printed projects built", "results of tests"])
      expect(said).toContain(`0.01 GB  ${what === "results of tests" ? join(home, "cache/v1") : what}`);
    expect([said.includes("0.02 GB would be freed"), built.filter((p) => !existsSync(p))]).toEqual([true, []]);
    expect(run("--all").out).toContain("0.02 GB freed");
    expect([built.filter((p) => existsSync(p)), own.filter((p) => !existsSync(p))]).toEqual([[], []]);
  });

  it("leaves the folder where a landing is checked", async () => {
    const lib = write("tmp/queue/ground/src/target/debug/build/syn/a/lib.rlib");
    write("tmp/queue/ground/.gitignore", "target/\n");
    Bun.spawnSync(["git", "init", "-q", join(home, "tmp/queue/ground")]);
    const code = `await (await import(${JSON.stringify(join(ROOT, "scripts/lib/lock.ts"))})).tryLock(process.argv[1]); console.log("held"); await Bun.sleep(1e6)`;
    const landing = Bun.spawn(["bun", "-e", code, join(home, "tmp/queue/lock")], { stdout: "pipe" });
    await landing.stdout.getReader().read();
    expect([run("--all").out.includes("a landing is checked in tmp/queue/ground"), existsSync(lib)]).toEqual([true, true]);
    landing.kill();
    await landing.exited;
    expect([run("--all").out.includes("0.01 GB freed"), existsSync(lib)]).toEqual([true, false]);
  });
});
