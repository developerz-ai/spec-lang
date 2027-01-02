import { afterAll, describe, expect, it } from "bun:test";
import { cpSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, utimesSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { PRINTERS } from "./gate/sources.ts";
import { ROOT } from "./lib/files.ts";
import { lock } from "./lib/lock.ts";
import { LANGUAGES, tidy, tidyTmp } from "./tidy.ts";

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

  const ground = join(home, "tmp/queue/ground");
  /** Two of one product, of which the first is old; both. */
  const oldUnits = (root: string): string[] =>
    ["old", "new"].map((name, i) => {
      const lib = write(join(root, `src/target/debug/build/spec-lang-ir/${name}/lib.rlib`));
      const at = new Date(Date.now() - (400 - i * 100) * 60_000);
      utimesSync(lib, at, at);
      return lib;
    });

  it("says of each folder what it has freed there, and looks at nothing else", () => {
    for (const file of ["scripts/tidy.ts", "scripts/lib"]) cpSync(join(ROOT, file), join(home, file), { recursive: true });
    write(".gitignore", "tmp/\ntarget/\nnode_modules/\ndist/\n.env\ncache/\n");
    Bun.spawnSync(["git", "init", "-q", home]);
    const [old = "", last = ""] = oldUnits("");
    const said = "  0.01 GB  freed in src/target\n0.01 GB freed; bin/tidy --all --dry-run says what else can be built again\n";
    expect([run().out, existsSync(old), existsSync(last)]).toEqual([said, false, true]);
    rmSync(join(home, "src/target"), { recursive: true });
  });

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

  it("frees the whole project, also when it is called in one of its worktrees", () => {
    const git = (...args: string[]) =>
      expect(Bun.spawnSync(["git", "-c", "user.name=a", "-c", "user.email=a@example.com", ...args], { cwd: home }).exitCode).toBe(0);
    git("add", "scripts", ".gitignore");
    git("commit", "-qm", "start");
    for (const name of ["a", "b"]) git("worktree", "add", "-q", "--detach", `.claude/worktrees/${name}`);
    const olds = ["", ".claude/worktrees/a", ".claude/worktrees/b"].map((root) => oldUnits(root)[0] ?? "");
    const there = join(home, ".claude/worktrees/a");
    const r = Bun.spawnSync(["bun", join(there, "scripts/tidy.ts")], {
      cwd: there,
      env: { ...process.env, SPEC_LANG_CACHE: join(home, "cache") },
    });
    const said = ["src/target", ".claude/worktrees/a/src/target", ".claude/worktrees/b/src/target"].map(
      (at) => `  0.01 GB  freed in ${at}\n`,
    );
    expect([r.stdout.toString(), olds.filter((old) => existsSync(old))]).toEqual([expect.stringContaining(said.join("")), []]);
    for (const name of ["a", "b"]) git("worktree", "remove", "--force", `.claude/worktrees/${name}`);
    rmSync(join(home, "src/target"), { recursive: true });
  });

  it("goes behind a landing that waits, and has the lock of the queue for its folder alone", async () => {
    write("tmp/queue/ground/.gitignore", "target/\n");
    Bun.spawnSync(["git", "init", "-q", ground]);
    const [old = ""] = oldUnits("tmp/queue/ground");
    const [own = ""] = oldUnits("");
    write("tmp/queue/tickets/a.json", "{}");
    const { out } = run();
    expect([out.includes("left as it is: tmp/queue/ground, where a landing is checked"), existsSync(old), existsSync(own)]).toEqual([
      true,
      true,
      false,
    ]);
    rmSync(join(home, "tmp/queue/tickets/a.json"));

    // One that hangs, as on a disk that does not answer: the queue goes on.
    write("bin/du", `#!/bin/sh\necho $$ > ${home}/hangs\nexec sleep 60\n`);
    Bun.spawnSync(["chmod", "+x", join(home, "bin/du")]);
    const hung = Bun.spawn(["bun", join(home, "scripts/tidy.ts"), "--all"], {
      cwd: home,
      env: { ...process.env, SPEC_LANG_CACHE: join(home, "cache"), PATH: `${home}/bin:${process.env.PATH}` },
      stdout: "ignore",
    });
    for (const end = Date.now() + 20_000; !existsSync(join(home, "hangs")) && Date.now() < end; ) await Bun.sleep(20);
    expect([existsSync(join(home, "hangs")), existsSync(join(home, "tmp/queue/lock"))]).toEqual([true, false]);
    process.kill(Number(readFileSync(join(home, "hangs"), "utf8")));
    hung.kill();
    await hung.exited;
    rmSync(join(home, "bin"), { recursive: true });
    expect([run().out.includes("freed in tmp/queue/ground/src/target"), existsSync(old)]).toEqual([true, false]);
    for (const dir of [join(home, "src/target"), join(ground, "src/target")]) rmSync(dir, { recursive: true, force: true });
  }, 60_000);

  it("ends before the next folder when it is told to", () => {
    const units = oldUnits("tmp/own");
    expect([tidy(join(home, "tmp/own/src/target"), { goesOn: () => false }), units.every((u) => existsSync(u))]).toEqual([
      { freed: 0, busy: [] },
      true,
    ]);
    expect(tidy(join(home, "tmp/own/src/target")).freed).toBeGreaterThan(5e6);
    rmSync(join(home, "tmp/own"), { recursive: true });
  });

  it("leaves the folder where a landing is checked", async () => {
    const lib = write("tmp/queue/ground/src/target/debug/build/syn/a/lib.rlib");
    write("tmp/queue/ground/.gitignore", "target/\n");
    Bun.spawnSync(["git", "init", "-q", join(home, "tmp/queue/ground")]);
    const code = `await (await import(${JSON.stringify(join(ROOT, "scripts/lib/lock.ts"))})).tryLock(process.argv[1]); console.log("held"); await Bun.sleep(1e6)`;
    const landing = Bun.spawn(["bun", "-e", code, join(home, "tmp/queue/lock")], { stdout: "pipe" });
    await landing.stdout.getReader().read();
    expect([run("--all").out.includes("left as it is: tmp/queue/ground, where a landing is checked"), existsSync(lib)]).toEqual([
      true,
      true,
    ]);
    // Whoever only asks is told the same, and not that it would be freed.
    for (const all of [["--all"], []]) {
      const { out } = run(...all, "--dry-run");
      expect(out).toContain("left as it is: tmp/queue/ground, where a landing is checked\n");
      expect([all, out.includes("tmp/queue/ground/src/target"), /^0\.00 GB would be freed/m.test(out)]).toEqual([all, false, true]);
    }
    landing.kill();
    await landing.exited;
    expect(run("--all", "--dry-run").out).toContain("0.01 GB would be freed");
    expect([run("--all").out.includes("0.01 GB freed"), existsSync(lib)]).toEqual([true, false]);
  });
});

describe("the tmp/ of a worktree", () => {
  const root = join(target, "worktree");
  const write = (path: string, minutesAgo: number): string => {
    const file = join(root, "tmp", path);
    mkdirSync(join(file, ".."), { recursive: true });
    writeFileSync(file, "x".repeat(5000));
    const at = new Date(Date.now() - minutesAgo * 60_000);
    utimesSync(file, at, at);
    return file;
  };

  it("loses what judges printed and built and have not used since, a language at a time, and keeps what they know", async () => {
    const old = [write("corpus/apps/cpp/app-a/build/a", 300), write("strangers/ruby/a.rb", 300)];
    const kept = [
      write("corpus/apps/rust/app-a/main.rs", 300), // of a build with the next
      write("corpus/apps/rust/app-b/main.rs", 5),
      write("corpus/results/ts/a.jsonl", 9000),
      write("notes.md", 9000),
    ];
    expect(await tidyTmp(root, { dryRun: true })).toBeGreaterThanOrEqual(10_000);
    expect([...old, ...kept].filter((p) => !existsSync(p))).toEqual([]);
    await tidyTmp(root);
    expect([old.filter((p) => existsSync(p)), kept.filter((p) => !existsSync(p))]).toEqual([[], []]);
  });

  it("is left to a judge that is at work there, in its language, with the lock that says so", async () => {
    const held = [write("corpus/projects/ts/a.ts", 300), write("strangers/apps/ts/a.ts", 300)];
    const free = [write("corpus/projects/ruby/a.rb", 300)];
    const judges = [await lock(join(root, "tmp/corpus/locks/ts"), () => {}), await lock(join(root, "tmp/strangers/locks/ruby"), () => {})];
    const locks = ["corpus/locks/ts", "strangers/locks/ruby"].map((at) => join(root, "tmp", at));
    for (const at of locks) utimesSync(at, new Date(0), new Date(0)); // it has been at work for long
    await tidyTmp(root);
    expect([...held, ...locks].filter((p) => !existsSync(p))).toEqual([]);
    expect(free.filter((p) => existsSync(p))).toEqual([]);
    expect(LANGUAGES).toEqual(Object.keys(PRINTERS));
    for (const release of judges) release();
    await tidyTmp(root);
    expect(held.filter((p) => existsSync(p))).toEqual([]);
    expect(readdirSync(join(root, "tmp/corpus/locks"))).toEqual([]);
  });

  it("keeps the newest toolchain however old, and each that a run may have begun with", async () => {
    const old = write("toolchain/a/spec-lang", 500);
    const kept = [write("toolchain/b/spec-lang", 200), write("toolchain/c/spec-lang", 100)];
    await tidyTmp(root, { minutes: 1 });
    expect([existsSync(old), ...kept.map((p) => existsSync(p))]).toEqual([false, true, true]);
    // A judge that is still at work asks the binary that it began with again and again, however long it takes.
    const followed = write("toolchain/a/spec-lang", 500);
    const release = await lock(join(root, "tmp/corpus/locks/rust"), () => {});
    await tidyTmp(root);
    expect(existsSync(followed)).toBe(true);
    release();
    await tidyTmp(root);
    expect(existsSync(followed)).toBe(false);
    const alone = join(target, "alone");
    mkdirSync(join(alone, "tmp/toolchain/a"), { recursive: true });
    expect(await tidyTmp(alone)).toBe(0);
    expect(existsSync(join(alone, "tmp/toolchain/a"))).toBe(true);
  });
});
