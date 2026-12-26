// The queue on a toy repository, checked on this machine. On GitHub: remote.test.ts.
import { describe, expect, it } from "bun:test";
import { chmodSync, cpSync, existsSync, mkdirSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { ROOT } from "../lib/files.ts";
import { builds, untilBuilt } from "./builds.ts";
import { readCopy } from "./copy.ts";
import { home as homeOf } from "./home.ts";
import { PROFILE } from "./queue.ts";
import { refusal } from "./red.ts";
import {
  all,
  copy,
  env,
  git,
  hold,
  home,
  land,
  n,
  onBranch,
  read,
  runs,
  type Started,
  says,
  start,
  take,
  titles,
  together,
  toys,
  until,
  waits,
  write,
} from "./toy.ts";

toys();

describe("a landing", () => {
  it("is one commit on the branch, and the checkout of the repository stays as it is", async () => {
    const [head, made] = [git("rev-parse", "HEAD"), await take("a")];
    expect(made.out).toContain("made: .claude/worktrees/a");
    writeFileSync(join(copy("a"), "a.txt"), "good\n");
    mkdirSync(join(copy("a"), "tmp"));
    writeFileSync(join(copy("a"), "tmp/notes"), "mine\n");
    const { code, out } = await land("a", "a good one\n\nand why");
    expect(out).toContain("landed on queue as");
    expect(code).toBe(0);
    expect(git("log", "-1", "--format=%B", "queue")).toBe("a good one\n\nand why");
    expect(onBranch("a.txt")).toBe("good");
    expect(git("ls-tree", "--name-only", "-r", "queue")).not.toContain("notes");
    expect([git("rev-parse", "HEAD"), git("status", "--porcelain"), git("branch", "--show-current")]).toEqual([head, "", "main"]);
  });

  it("tells the gate which files it changes, ends its message as the repository wants it, and says what was red once", async () => {
    git("config", "queue.trailer", "Checked-by: the queue");
    await take("a");
    writeFileSync(join(copy("a"), "a.txt"), "FLAKY\n");
    writeFileSync(join(copy("a"), "base.txt"), "1\n");
    const { out } = await land("a");
    expect(read(join(home, "tmp/queue/changed")).split("\n")).toEqual(["a.txt", "base.txt"]);
    expect(git("log", "-1", "--format=%B", "queue")).toBe("from a\n\nChecked-by: the queue");
    expect(out).toContain("green only when repeated: x::y a_test");
  });

  it("has a log of its own: nothing is left in it of a longer one that had the same name", async () => {
    await take("a");
    write("a", { "a.txt": "BAD\n" });
    const log = join(home, "tmp/queue/logs/a.log");
    mkdirSync(dirname(log), { recursive: true });
    writeFileSync(log, "red: of yesterday\n".repeat(99));
    expect((await land("a")).code).toBe(1);
    expect(read(log)).not.toContain("of yesterday");
  });

  it("finds no folder that one before it left behind with nothing but what was built there", async () => {
    await together({ b: { "b.txt": "b\n" } }); // so that a's red run is the last that anybody asks
    await take("a");
    write("a", { "pocs/new/a.txt": "a\n", "a.txt": "BAD\n" });
    expect((await land("a")).code).toBe(1);
    expect(existsSync(join(home, "tmp/queue/ground/pocs/new/tmp/x"))).toBe(true);
    writeFileSync(join(copy("b"), "b.txt"), "b2\n");
    expect((await land("b")).code).toBe(0);
    expect(existsSync(join(home, "tmp/queue/ground/pocs/new"))).toBe(false);
  });

  it("that is red changes nothing and says what is red", async () => {
    await take("a");
    writeFileSync(join(copy("a"), "a.txt"), "BAD\n");
    const { code, out } = await land("a");
    expect(code).toBe(1);
    expect(out).toContain("NOT landed");
    expect(out).toContain("toy: bad a.txt");
    expect(titles()).toEqual(["start"]);
    expect(read(join(copy("a"), "a.txt"))).toBe("BAD\n");
    writeFileSync(join(copy("a"), "a.txt"), "good now\n");
    expect((await land("a")).code).toBe(0);
  });

  it("is not blamed for what another hand left red on the branch, only for its own", async () => {
    await take("a");
    await take("b");
    writeFileSync(join(home, "base.txt"), "1\nBAD UGLY\n3\n4\n5\n");
    git("commit", "-qam", "red, past the queue");
    git("update-ref", "refs/heads/queue", "HEAD");
    writeFileSync(join(copy("a"), "a.txt"), "a\n");
    const { code, out } = await land("a");
    expect([code, titles()[0]]).toEqual([0, "from a"]);
    expect(out).toContain("red already: toy: bad base.txt; toy: ugly base.txt");
    expect(out).toContain("red on queue before it and still: toy: bad base.txt; toy: ugly base.txt");
    // Known now: the next one is told of its own at once, and of nothing else.
    writeFileSync(join(copy("b"), "b.txt"), "BAD\n");
    const told = await land("b");
    expect([told.code, told.out.includes("nobody has asked yet")]).toEqual([1, false]);
    expect(told.out).toContain("green without it:\n  toy: bad b.txt\n---");
  });

  it("is not blamed for a leg that nobody has asked since the branch moved", async () => {
    const far = async (name: string, text: string) => {
      await take(name);
      writeFileSync(join(copy(name), "far.txt"), text);
      return land(name);
    };
    expect((await far("a", "FAR\n")).out).toContain("green without it:\n  far");
    writeFileSync(join(home, "far.txt"), "FAR\n");
    git("add", "far.txt");
    git("commit", "-qm", "red, past the queue");
    git("update-ref", "refs/heads/queue", "HEAD");
    // This one is asked nothing about far, and so knows nothing of it.
    await take("b");
    writeFileSync(join(copy("b"), "b.txt"), "b\n");
    expect((await land("b")).code).toBe(0);
    const { code, out } = await far("c", "FAR\nmore\n");
    expect([code, out.includes("red already: far")]).toEqual([0, true]);
  });

  it("knows what is red on the branch until that was asked and is green", async () => {
    writeFileSync(join(home, "far.txt"), "FAR\n");
    git("add", "far.txt");
    git("commit", "-qm", "red, past the queue");
    git("update-ref", "refs/heads/queue", "HEAD");
    const far = async (text: string) => {
      await take("a");
      write("a", { "far.txt": text });
      return land("a");
    };
    expect((await far("FAR 1\n")).out).toContain("red already: far");
    await take("b");
    write("b", { "b.txt": "b\n" });
    expect((await land("b")).code).toBe(0); // which asks nothing of far
    const again = await far("FAR 2\n");
    expect([again.code, again.out.includes("asked now")]).toEqual([0, false]);
    expect((await far("mended\n")).code).toBe(0);
    const broken = await far("FAR 3\n");
    expect([broken.code, broken.out.includes("green without it:\n  far")]).toEqual([1, true]);
  });

  it("is shown the logs of what is newly red, not of what was red before", () => {
    const red = ["old", "new"].map((leg) => {
      const log = join(home, `${leg}.log`);
      writeFileSync(log, `why ${leg} is red\n`);
      return { leg, failed: ["x"], log };
    });
    const says = refusal(["new: x"], red);
    expect([says.includes("why new is red"), says.includes("why old is red")]).toEqual([true, false]);
    // Of a job on GitHub, where bun names every file and every test: what passed would push out what is wrong.
    writeFileSync(join(home, "new.log"), `error: 1 is not 2\n${"::group::a.test.ts:\n(pass) one\n::endgroup::\n".repeat(40)}`);
    expect(refusal(["new: x"], red)).toEndWith("error: 1 is not 2");
  });

  it("whose gate stops without an answer is not called red", async () => {
    await take("a");
    writeFileSync(join(copy("a"), "a.txt"), "STOP\n");
    const { code, out } = await land("a");
    expect(code).toBe(1);
    expect(out).toContain("bin/check stopped before it could say what is red");
    expect(out).toContain("no space left");
    expect(out).not.toContain("green without it");
  });

  // Root reads every file.
  it.skipIf(process.getuid?.() === 0)(
    "reads a worktree again when it could not be read, and says in the end that something writes in it",
    async () => {
      await take("a");
      const file = join(copy("a"), "a.txt");
      writeFileSync(file, "a\n");
      chmodSync(file, 0);
      const { code, out } = await land("a");
      expect([code, titles()]).toEqual([1, ["start"]]);
      expect(out).toContain("the worktree a could not be read, 3 times over: does something write in it");
      expect(existsSync(join(home, "tmp/queue/tickets/a.json"))).toBe(false);
      const said = join(home, "said");
      const child = Bun.spawn([join(copy("a"), "bin/land"), "from a"], { env, stdout: Bun.file(said) });
      await until(() => existsSync(said) && read(said).includes("it is read again"));
      chmodSync(file, 0o644);
      expect(await child.exited).toBe(0);
    },
  );

  it("lays out the programs it hands in, also one that no hook has seen", async () => {
    await take("a");
    const binary = join(home, "spec-lang");
    writeFileSync(binary, '#!/bin/sh\n[ "$1" = parse ] || sed -i "s/  */ /g" "$2"\n', { mode: 0o755 });
    mkdirSync(join(copy("a"), "libs/x"), { recursive: true });
    writeFileSync(join(copy("a"), "libs/x/x.slg"), "fn x()  =  1;\n");
    const child = Bun.spawn([join(copy("a"), "bin/land"), "from a"], { env: { ...env, SPEC_LANG: binary }, stdout: "pipe" });
    expect(await new Response(child.stdout).text()).toContain("laid out anew before it is handed in: libs/x/x.slg\n");
    expect(await child.exited).toBe(0);
    expect(git("show", "queue:libs/x/x.slg")).toBe("fn x() = 1;");
  });

  it("of nothing says so", async () => {
    await take("a");
    expect(await land("a")).toMatchObject({ code: 1, out: expect.stringContaining("nothing to land") });
  });

  it("needs a worktree, and a branch nobody has checked out", async () => {
    expect((await start(home, "land", "x").done).out).toContain("bin/take <name>, in the repository, makes one");
    git("config", "queue.branch", "main");
    expect((await take("a")).out).toContain("main is checked out");
  });
});

describe("a worktree", () => {
  it("gets what others landed, and keeps its own", async () => {
    await together({ a: { "a.txt": "a\n" }, b: { "b.txt": "b\n" } });
    await take("c");
    writeFileSync(join(copy("c"), "c.txt"), "c\n");
    writeFileSync(join(copy("a"), "base.txt"), "1\n2\n3\n4\nfive\n");
    await land("a", "five");
    writeFileSync(join(copy("c"), "base.txt"), "one\n2\n3\n4\n5\n");
    const { code } = await start(copy("c"), "take").done;
    expect(code).toBe(0);
    expect(["a.txt", "b.txt", "c.txt", "base.txt"].map((f) => read(join(copy("c"), f)))).toEqual([
      "a\n",
      "b\n",
      "c\n",
      "one\n2\n3\n4\nfive\n",
    ]);
  });

  it("is not given other files under a build that somebody has started there", async () => {
    await take("a");
    const cargo = (parent?: string) => {
      const code = parent
        ? `Bun.spawn(${JSON.stringify([process.execPath, "-e", "await Bun.sleep(60000)"])}, { argv0: "cargo" }); await Bun.sleep(60000)`
        : "await Bun.sleep(60000)";
      return Bun.spawn([process.execPath, "-e", code], { cwd: join(copy("a"), "scripts"), argv0: parent ?? "cargo" });
    };
    const editor = cargo("rust-analyzer");
    await Bun.sleep(300);
    expect((await take("a")).out).not.toContain("waits");
    if (process.platform !== "linux") return editor.kill();

    const build = cargo();
    const heard: string[] = [];
    const over = untilBuilt(copy("a"), (text) => heard.push(text), 100);
    await until(() => heard.length > 2);
    expect(heard[1]).toMatch(/^still waits, \d+ s: `cargo -e /);
    write("a", { "a.txt": "a\n" });
    const landing = Bun.spawn([join(copy("a"), "bin/land"), "from a"], { cwd: copy("a"), env, stdout: "pipe" });
    let said = "";
    const hears = (async () => {
      for await (const chunk of landing.stdout) said += new TextDecoder().decode(chunk);
    })();
    await until(() => said.includes("waits with the files of others until `cargo -e "));
    expect(said).toMatch(/^landed on queue as (.|\n)+\nwaits with/m);
    expect((await start(copy("a"), "take", "--now").done).out).toContain("up to date: ");
    build.kill();
    expect(await landing.exited).toBe(0);
    await Promise.all([hears, over]);
    expect(said).toMatch(/\nup to date: .+\n$/);

    // One that is told where to build is there, wherever it was called.
    const [here, at] = [realpathSync(copy("a")), join(copy("a"), "scripts/Cargo.toml")];
    const told = (...args: string[]) =>
      Bun.spawn([process.execPath, "-e", "await Bun.sleep(60000)", ...args], { cwd: home, argv0: "cargo" });
    for (const args of [["--manifest-path", at], [`--manifest-path=${at}`], ["--manifest-path", relative(home, at)]]) {
      const one = told(...args);
      await until(() => builds(here).length === 1);
      one.kill();
      await one.exited;
    }
    const other = told("--manifest-path", join(home, "scripts/Cargo.toml"));
    await Bun.sleep(300);
    expect(builds(here)).toEqual([]);
    other.kill();
    editor.kill(); // its cargo is nobody's from here on
  }, 60_000);

  it("may lie elsewhere, under any name of a folder, and is found again by its own", async () => {
    const elsewhere = join(all, `elsewhere-${n}`, "tree");
    expect((await start(home, "take", "a", elsewhere).done).code).toBe(0);
    expect(existsSync(copy("a"))).toBe(false);
    writeFileSync(join(elsewhere, "a.txt"), "a\n");
    expect((await start(elsewhere, "land", "from elsewhere").done).code).toBe(0);
    await together({ b: { "b.txt": "b\n" } });
    expect((await take("a")).code).toBe(0);
    expect(read(join(elsewhere, "b.txt"))).toBe("b\n");
    expect((await start(home, "take", "a", join(all, "third")).done).out).toContain(`the worktree a lies in ${elsewhere}`);
  });

  it("is a worktree in which git shows what its agent has changed, and nothing once that has landed", async () => {
    const status = (name: string): string =>
      Bun.spawnSync(["git", "status", "--porcelain"], { cwd: copy(name), env })
        .stdout.toString()
        .trim();
    await take("a");
    expect([status("a"), git("worktree", "list").split("\n").length]).toEqual(["", 2]);
    write("a", { "a.txt": "a\n", "base.txt": "of a\n" });
    expect(status("a")).toBe("M base.txt\n?? a.txt");
    await together({ b: { "b.txt": "b\n" } });
    expect((await start(copy("a"), "take").done).code).toBe(0);
    expect([status("a"), read(join(copy("a"), "b.txt"))]).toEqual(["M base.txt\n?? a.txt", "b\n"]);
    expect((await land("a")).code).toBe(0);
    expect(status("a")).toBe("");
    expect([git("worktree", "remove", copy("a")), existsSync(copy("a"))]).toEqual(["", false]);
    expect((await take("a")).out).toContain("made: .claude/worktrees/a");
  });

  it("lands what its agent has committed there as it does what it has not", async () => {
    await take("a");
    write("a", { "a.txt": "a\n" });
    for (const args of [
      ["add", "-A"],
      ["commit", "-qm", "a step"],
    ])
      Bun.spawnSync(["git", ...args], { cwd: copy("a"), env });
    write("a", { "b.txt": "b\n" });
    expect((await land("a", "both")).code).toBe(0);
    expect([titles(), git("show", "--name-only", "--format=", "queue")]).toEqual([["both", "start"], "a.txt\nb.txt"]);
  });

  it("is not removed with what its agent has committed there and not landed, once it was taken again", async () => {
    await take("a");
    write("a", { "a.txt": "a\n" });
    for (const args of [
      ["add", "-A"],
      ["commit", "-qm", "a step"],
    ])
      Bun.spawnSync(["git", ...args], { cwd: copy("a"), env });
    expect((await take("a")).code).toBe(0);
    git("worktree", "remove", copy("a"));
    expect(read(join(copy("a"), "a.txt"))).toBe("a\n");
    expect((await land("a")).code).toBe(0);
    git("worktree", "remove", copy("a"));
    expect(existsSync(copy("a"))).toBe(false);
  });

  it("is made again when somebody has deleted the folder", async () => {
    await take("a");
    rmSync(copy("a"), { recursive: true });
    expect((await take("a")).code).toBe(0);
    expect(existsSync(join(copy("a"), "base.txt"))).toBe(true);
  });

  it("is what bin/take made, no folder that was copied from one and no other worktree: neither knows what it stands on", async () => {
    await take("a");
    const second = join(all, `second-${n}`);
    cpSync(copy("a"), second, { recursive: true });
    writeFileSync(join(second, "second.txt"), "second\n");
    const other = join(home, ".claude/worktrees/other");
    git("worktree", "add", "-q", "--detach", other);
    for (const folder of [second, other]) {
      const { code, out } = await start(folder, "land", "of nobody knows what").done;
      expect([code, out]).toEqual([1, expect.stringContaining("bin/take <name>, in the repository")]);
      expect(existsSync(join(folder, "tmp/queue"))).toBe(false);
    }
    expect([titles(), readCopy(copy("a"))?.name]).toEqual([["start"], "a"]);
  });

  it("that lacks hundreds of files is refused at once; --undo means it", async () => {
    await take("a");
    write("a", Object.fromEntries(Array.from({ length: 201 }, (_, i) => [`many/${i}`, `${i}\n`])));
    expect((await land("a")).code).toBe(0);
    rmSync(join(copy("a"), "many"), { recursive: true });
    const refused = await land("a");
    expect([refused.code, refused.out]).toEqual([1, expect.stringContaining("201 files are missing in the worktree")]);
    expect((await start(copy("a"), "land", "--undo", "away").done).code).toBe(0);
    expect(titles()).toEqual(["away", "from a", "start"]);
  });

  it("with old files in it is refused, by what each of them would take back; --undo means it", async () => {
    const files = (text: string) => Object.fromEntries([1, 2, 3, 4].map((i) => [`${i}.txt`, `${text} ${i}\n`]));
    await together({ a: files("old") });
    await together({ a: files("new") });
    await take("b");
    write("b", { ...files("old"), "b.txt": "b\n" });
    const { code, out } = await land("b");
    expect([code, out]).toEqual([1, expect.stringMatching(/4 files would go back to exactly .*\n {2}1\.txt, which \S+ from a changed\n/)]);
    write("b", { "4.txt": "new 4\n" });
    expect((await land("b")).code).toBe(0); // three may
    write("b", files("new"));
    write("b", { "4.txt": "old 4\n" });
    expect((await land("b")).code).toBe(1);
    expect((await start(copy("b"), "land", "--undo", "back").done).code).toBe(0);
  });

  it("is handed in once at a time", async () => {
    await take("slow");
    write("slow", { "slow.txt": "SLOW\n" });
    const first = start(copy("slow"), "land", "never");
    await waits("slow");
    expect(await land("slow")).toMatchObject({ code: 1, out: expect.stringContaining("slow has handed in already") });
    first.child.kill("SIGKILL");
  });

  it("is tried as a landing would check it: with what others landed, and as it is itself", async () => {
    await together({ a: { "a.txt": "a\n" }, b: { "b.txt": "b\n" } });
    writeFileSync(join(copy("b"), "b.txt"), "b2\n");
    writeFileSync(join(copy("a"), "a.txt"), "a2\n");
    await land("a", "more");
    expect([readCopy(copy("b"))?.name, readCopy(home)]).toEqual(["b", undefined]);
    const { commit, conflicts } = homeOf(copy("b")).queue.merged("b", copy("b"));
    expect([conflicts, git("show", `${commit}:a.txt`), git("show", `${commit}:b.txt`)]).toEqual([[], "a2", "b2"]);
    expect(onBranch("b.txt")).toBe("b");
  });

  it("that adds a row to a table goes with one that adds another in the same place, landing and taking", async () => {
    const table = (...rows: string[]) => ["| Name | Is |", "|---|---|", ...rows.map((r) => `| ${r} |`), "", "## Limits", ""].join("\n");
    await together({ a: { "index.md": table("x | 1") } });
    const answers = await together({ a: { "index.md": table("x | 1", "a | 2") }, b: { "b.txt": "b\n" } });
    expect([answers.a?.code, answers.b?.code]).toEqual([0, 0]);
    await take("c");
    writeFileSync(join(copy("c"), "index.md"), table("x | 1", "a | 2", "c | 3"));
    writeFileSync(join(copy("a"), "index.md"), table("x | 1", "a | 2", "d | 4"));
    writeFileSync(join(copy("b"), "index.md"), table("x | 1", "a | 2", "e | 5"));
    await land("a", "d");
    expect((await start(copy("b"), "take").done).code).toBe(0);
    expect(read(join(copy("b"), "index.md"))).toBe(table("x | 1", "a | 2", "d | 4", "e | 5"));
    expect((await land("c")).code).toBe(0);
    expect(`${onBranch("index.md")}\n`).toBe(table("x | 1", "a | 2", "d | 4", "c | 3"));
  });

  it("that takes its own side out of a program's `refused` goes with one that takes out another; the last takes the file", async () => {
    const [program, refused] = ["src/corpus/f01-records/main.slg", "src/corpus/f01-records/refused"];
    await together({ a: { [program]: "good\n", [refused]: "# why\nts E-X\nruby E-X\ncpp E-X\n", "libs/core.slg": "good\n" } });
    await take("b");
    write("a", { [refused]: "# why\nruby E-X\ncpp E-X\n" });
    write("b", { [refused]: "# why\nts E-X\ncpp E-X\n" });
    const first = await together({ a: {}, b: {} });
    expect([first.a?.code, first.b?.code, onBranch(refused)]).toEqual([0, 0, "# why\ncpp E-X"]);
    write("a", { [refused]: "# why\n" });
    expect((await land("a")).code).toBe(0);
    expect(git("ls-tree", "--name-only", "-r", "queue", "src").split("\n")).toEqual([program]);
    expect(existsSync(join(copy("a"), refused))).toBe(false);
  });

  it("of a worktree that git was told to go to the branch counts from there, and takes back nothing", async () => {
    for (const name of ["a", "b"]) await take(name);
    const inA = (...args: string[]) => Bun.spawnSync(["git", ...args], { cwd: copy("a"), env }).exitCode;
    write("b", { "base.txt": "1\nb\n3\n4\n5\n" });
    expect((await land("b")).code).toBe(0);
    expect(inA("checkout", "-q", "--detach", "queue")).toBe(0);
    write("a", { "a.txt": "a\n" });
    // On the same line once more: held against what `a` was taken at, both would have changed it.
    write("b", { "base.txt": "1\nb2\n3\n4\n5\n" });
    expect((await land("b")).code).toBe(0);
    expect([(await land("a")).code, onBranch("base.txt"), onBranch("a.txt")]).toEqual([0, "1\nb2\n3\n4\n5", "a"]);

    // Told to stand there with its older files: they are no change of its own.
    write("b", { "base.txt": "1\nb3\n3\n4\n5\n" });
    expect((await land("b")).code).toBe(0);
    expect(inA("reset", "-q", "--mixed", "queue")).toBe(0);
    write("a", { "a.txt": "a2\n" });
    expect([(await land("a")).code, onBranch("base.txt"), onBranch("a.txt")]).toEqual([0, "1\nb3\n3\n4\n5", "a2"]);
  });

  it("that conflicts is refused, and marked by take", async () => {
    await together({ a: { "base.txt": "A\n2\n3\n4\n5\n" } });
    await take("b"); // on what a landed
    writeFileSync(join(copy("a"), "base.txt"), "AA\n2\n3\n4\n5\n");
    writeFileSync(join(copy("b"), "base.txt"), "B\n2\n3\n4\n5\n");
    await land("a", "again");
    const { code, out } = await land("b");
    expect([code, out.includes("conflict with what landed since"), out.includes("base.txt")]).toEqual([1, true, true]);
    expect((await start(copy("b"), "take").done).out).toContain("CONFLICTS, marked in these files:\n  base.txt");
    expect(read(join(copy("b"), "base.txt"))).toContain("<<<<<<<");
    writeFileSync(join(copy("b"), "base.txt"), "AB\n2\n3\n4\n5\n");
    expect((await land("b")).code).toBe(0);
    expect(onBranch("base.txt")).toStartWith("AB");
  });

  it("that was sent back is said for an hour, why and what is next, to whoever asks and in its worktree first", async () => {
    for (const name of ["a", "b", "c"]) await take(name);
    write("a", { "a.txt": "BAD\n" });
    write("b", { "base.txt": "1\nb\n3\n4\n5\n" });
    write("c", { "base.txt": "1\nc\n3\n4\n5\n" });
    expect([(await land("b")).code, (await land("a")).code, (await land("c")).code]).toEqual([0, 1, 1]);
    const status = async () => (await start(home, "land", "--status").done).out.replace(/\d\d:\d\d:\d\d/g, "at");
    const ofA = "a did not land, at: red: toy: bad a.txt (next: mend it, bin/land)";
    const ofC = "c did not land, at: conflict in base.txt (next: bin/take, solve what it marks, bin/land)";
    expect(await status()).toBe(`no run; ${ofC}; ${ofA}\n`);
    expect((await start(copy("c"), "take").done).out).toStartWith("c did not land, ");
    write("a", { "a.txt": "good\n" });
    expect([(await land("a")).code, await status()]).toEqual([0, `no run; ${ofC}\n`]);
    const back = join(home, "tmp/queue/back/c.json");
    writeFileSync(back, JSON.stringify({ ...JSON.parse(read(back)), at: Date.now() - 61 * 60_000 }));
    expect(await status()).toBe("no run\n");
  });

  it("that conflicts is told so at once, while others are checked", async () => {
    for (const name of ["near", "later", "slow"]) await take(name);
    write("near", { "base.txt": "near\n" });
    write("later", { "base.txt": "later\n" });
    write("slow", { "slow.txt": "SLOW\n" });
    mkdirSync(join(home, "tmp/queue"), { recursive: true });
    writeFileSync(join(home, "tmp/queue/hold"), "");
    const first = together({ a: { "base.txt": "A\n" } });
    await until(() => existsSync(join(home, "tmp/queue/runs")));
    const slow = start(copy("slow"), "land", "never");
    await waits("slow");
    const near = land("near");
    await waits("near");
    rmSync(join(home, "tmp/queue/hold"));
    expect((await first).a?.code).toBe(0);
    for (const told of [near, land("later")]) expect(await told).toMatchObject({ code: 1, out: expect.stringContaining("base.txt") });
    slow.child.kill("SIGKILL");
  });

  it("takes the layout the queue gave it, and what is written while it waits is kept for later", async () => {
    await take("a");
    await take("slow");
    writeFileSync(join(copy("a"), "a.txt"), "x  y\nend\n");
    const landing = land("a");
    await until(() => existsSync(join(home, "tmp/queue/tickets/a.json")));
    writeFileSync(join(copy("a"), "a.txt"), "x  y\nend\nlater\n");
    expect((await landing).code).toBe(0);
    expect(onBranch("a.txt")).toBe("x y\nend");
    expect(read(join(copy("a"), "a.txt"))).toBe("x y\nend\nlater\n");
  });
});

describe("what lies in the folder of a run", () => {
  it("lands only where a tool mended it: what a test wrote there is named, and stays out", async () => {
    await take("a");
    const base = onBranch("base.txt");
    write("a", { "a.txt": "LITTER  here\n" });
    expect(await land("a")).toMatchObject({ code: 0, out: expect.stringMatching(/did not land: .*left\.txt/) });
    expect(onBranch("a.txt")).toBe("LITTER here");
    expect(onBranch("base.txt")).toBe(base);
    expect(git("ls-tree", "--name-only", "queue", "left.txt")).toBe("");
  });
});

describe("a reservation", () => {
  const reserve = (name: string, flag = "--reserve") => start(copy(name), "land", flag).done;
  const own = (name: string, text = `${name}\n`) => writeFileSync(join(copy(name), `${name}.txt`), text);
  const file = () => join(home, "tmp/queue/reserved.json");

  const lines = (first: string, last = "5") => ({ "base.txt": `${first}\n2\n3\n4\n${last}\n` });

  it("lets everybody land but the one that changes the same lines, which is told of it when the holder has landed", async () => {
    for (const name of ["a", "near", "b"]) await take(name);
    write("a", lines("A"));
    expect((await reserve("a")).code).toBe(0);
    const refused = await reserve("b");
    expect([refused.code, refused.out]).toEqual([1, expect.stringMatching(/^reserved for a since \d\d:\d\d:\d\d/)]);
    expect((await reserve("b", "--release")).out).toContain("not reserved for this one");
    write("near", lines("near"));
    const near = land("near");
    await waits("near");
    write("b", lines("1", "five"));
    expect((await land("b")).code).toBe(0);
    expect([titles(), existsSync(file())]).toEqual([["from b", "start"], true]);
    expect((await land("a")).code).toBe(0);
    const { code, out } = await near;
    expect([code, out.includes("conflict with what landed since"), out.includes("near changes what a has reserved")]).toEqual([
      1,
      true,
      true,
    ]);
    expect([titles(), onBranch("base.txt"), existsSync(file())]).toEqual([["from a", "from b", "start"], "A\n2\n3\n4\nfive", false]);
  });

  it("of a worktree that conflicts with the branch already keeps others from those files alone", async () => {
    for (const name of ["a", "b"]) await take(name);
    write("a", lines("A"));
    await together({ c: lines("C") });
    await reserve("a");
    await take("near");
    write("near", lines("C", "near"));
    const near = land("near");
    await waits("near");
    own("b");
    expect((await land("b")).code).toBe(0);
    expect(titles()).toEqual(["from b", "from c", "start"]);
    await reserve("a", "--release");
    expect((await near).code).toBe(0);
  });

  it("puts the one that has it first in the run it is in", async () => {
    await take("a");
    await reserve("a");
    expect(says(await together({ b: { "b.txt": "b\n" }, a: { "a.txt": "a\n" } }))).toContain("in one run: a, b");
  });

  it("ends when its copy is refused, when it is given back, and when it is too old", async () => {
    for (const name of ["a", "b"]) await take(name);
    await reserve("a");
    own("a", "BAD\n");
    expect([(await land("a")).code, existsSync(file())]).toEqual([1, false]);
    await reserve("a");
    expect([(await reserve("a", "--release")).out, existsSync(file())]).toEqual(["given back\n", false]);
    write("a", lines("A"));
    write("b", lines("B"));
    writeFileSync(file(), JSON.stringify({ name: "a", folder: copy("a"), at: Date.now() - 16 * 60_000 }));
    expect((await land("b")).code).toBe(0);
    expect((await reserve("b")).code).toBe(0);
  });

  it("ends with its owner when that is killed while it lands", async () => {
    for (const name of ["a", "b"]) await take(name);
    await reserve("a");
    own("a", "SLOW\n");
    const a = start(copy("a"), "land", "from a");
    await until(() => existsSync(join(home, "tmp/queue/slow")));
    own("b");
    const b = land("b");
    await waits("b");
    a.child.kill("SIGKILL");
    expect((await b).code).toBe(0);
    expect(titles()).toEqual(["from b", "start"]);
  });
});

describe("one run", () => {
  it("gives a test the time that the profile of landings gives it", () => {
    expect(read(join(ROOT, "src/.config/nextest.toml"))).toContain(`\n[profile.${PROFILE}]\nslow-timeout = `);
  });

  it("does not land what is taken back before its turn or while it is checked, and lands the others", async () => {
    const back = (name: string) => start(copy(name), "land", "--withdraw").done;
    await take("a");
    expect((await back("a")).out).toBe("a has nothing handed in\n");
    const release = await hold();
    write("a", { "a.txt": "a\n" });
    const early = land("a");
    await waits("a");
    expect((await start(home, "land", "--withdraw", "a").done).out).toBe("withdrawn before its turn\n");
    expect(await early).toEqual({ code: 1, out: expect.stringMatching(/withdrawn\n$/) });
    writeFileSync(join(home, "tmp/queue/hold"), "1");
    release();

    const run = together({ a: { "a.txt": "a\n" }, b: { "b.txt": "b\n" }, c: { "c.txt": "c\n" } });
    await until(() => existsSync(join(home, "tmp/queue/runs")));
    expect((await back("b")).out).toBe("withdrawn while it was checked: the run goes on for a, c\n");
    rmSync(join(home, "tmp/queue/hold"));
    const answers = await run;
    expect([answers.a?.code, answers.b?.code, answers.c?.code]).toEqual([0, 1, 0]);
    expect([titles(), runs().length]).toEqual([["from c", "from a", "start"], 2]);
  });

  it("does not land what somebody handed in who was ended meanwhile", async () => {
    for (const name of ["a", "b"]) {
      await take(name);
      write(name, { [`${name}.txt`]: `${name}\n` });
    }
    const release = await hold();
    writeFileSync(join(home, "tmp/queue/hold"), "");
    const [a, b] = ["a", "b"].map((name) => start(copy(name), "land", `from ${name}`)) as [Started, Started];
    for (const name of ["a", "b"]) await waits(name);
    b.child.kill("SIGSTOP"); // so that a leads
    release();
    await until(() => existsSync(join(home, "tmp/queue/runs")));
    b.child.kill("SIGKILL");
    await b.done;
    rmSync(join(home, "tmp/queue/hold"));
    const { code, out } = await a.done;
    expect([code, titles()]).toEqual([0, ["from a", "start"]]);
    const why = `b did not land, [\\d:]{8}: its bin/land, process ${b.child.pid}, has ended, .* \\(next: bin/land\\)`;
    expect(out).toMatch(new RegExp(`${why}\nno longer handed in: b; once more without`));
    const status = async () => (await start(home, "land", "--status").done).out;
    expect(await status()).toMatch(new RegExp(`^no run; ${why}\n$`));
    expect((await land("b")).code).toBe(0);
    expect(await status()).toBe("no run\n");
  });

  it("is said while its leader lives and no longer, and who else has the lock is named", async () => {
    await take("a");
    write("a", { "a.txt": "SLOW\n" });
    const a = start(copy("a"), "land", "never");
    await until(() => existsSync(join(home, "tmp/queue/slow")));
    const status = async () => (await start(home, "land", "--status").done).out;
    expect(await status()).toStartWith("a in one run since ");
    a.child.kill("SIGKILL");
    await a.done;
    const release = await hold();
    const by = process.platform === "linux" ? ": bun -e await" : "";
    expect(await status()).toMatch(new RegExp(`^no run, for process \\d+ has the lock for 0 min now${by}`));
    release();
    write("a", { "a.txt": "a\n" });
    expect([(await land("a")).code, await status()]).toEqual([0, "no run\n"]);
  });

  /** Worktrees hold several versions of these scripts at once: a form of a file that has been on \`main\` or the queue stays here. */
  it("reads what the scripts of older worktrees have written", async () => {
    await take("a");
    const state = (name: string, value: object) => {
      mkdirSync(dirname(join(home, "tmp/queue", name)), { recursive: true });
      writeFileSync(join(home, "tmp/queue", name), JSON.stringify(value));
    };
    const status = async () => (await start(home, "land", "--status").done).out;
    // 8dcf935d, 2026-12-25: a run does not say who leads it, and who was dropped is among the verdicts.
    state("run.json", { id: "1", of: ["b"], since: "10:28:19", at: [] });
    expect(await status()).toBe("no run\n");
    const release = await hold();
    expect(await status()).toBe("b in one run since 10:28:19\n");
    release();
    state("github.json", { why: "no way there", until: Date.now() + 60_000 });
    state("verdicts/a.json", { landed: false, says: "dropped at 10:00:00: its bin/land, process 1, has ended", dropped: true });
    expect(await status()).toBe("no run; a was dropped at 10:00:00: its bin/land, process 1, has ended\n");
    state("tickets/c.json", { name: "c", folder: copy("c"), commit: "0", message: "c", by: "999999999 0", at: 1 });
    write("a", { "a.txt": "a\n" });
    expect([(await land("a")).code, onBranch("a.txt"), (await status()).startsWith("no run; c did not land, ")]).toEqual([0, "a", true]);
  });

  it("begins without what waits for nobody any more, and says so", async () => {
    await take("a");
    write("a", { "a.txt": "a\n" });
    const release = await hold();
    const a = start(copy("a"), "land", "never");
    await waits("a");
    a.child.kill("SIGKILL");
    await a.done;
    const told = async () => (await start(home, "land", "--status").done).out.split("a did not land, ").length - 1;
    expect([await told(), await told()]).toEqual([1, 1]);
    release();
    const run = await together({ b: { "b.txt": "b\n" } });
    expect([run.b?.code, titles()]).toEqual([0, ["from b", "start"]]);
    // An answer that nobody has read yet stays for whoever waits for it.
    const answer = join(home, "tmp/queue/verdicts/a.json");
    writeFileSync(answer, JSON.stringify({ landed: true, says: "landed" }));
    expect((await start(copy("a"), "land", "--withdraw").done).out).toBe("a has nothing handed in\n");
    expect([await told(), existsSync(answer)]).toEqual([0, true]);
    writeFileSync(answer, JSON.stringify({ landed: false, says: "dropped", dropped: true })); // of an older script, read by nobody
    await start(copy("a"), "land", "--withdraw").done;
    expect(existsSync(answer)).toBe(false);
  });

  it("ends when the only one in it is taken back, and the next one is checked", async () => {
    for (const name of ["a", "b"]) await take(name);
    write("a", { "a.txt": "SLOW\n" });
    write("b", { "b.txt": "b\n" });
    const a = land("a");
    await until(() => existsSync(join(home, "tmp/queue/slow")));
    const b = land("b");
    await waits("b");
    expect((await start(copy("a"), "land", "--withdraw").done).out).toBe("withdrawn while it was checked\n");
    expect([(await a).code, (await b).code, titles()]).toEqual([1, 0, ["from b", "start"]]);
  });

  it("goes on when the folder its leader was started in is gone", async () => {
    const from = join(all, `gone-${n}`);
    mkdirSync(from);
    const answers = await together({ a: { "a.txt": "a\n" }, b: { "b.txt": "b\n" } }, from);
    expect([says(answers), answers.a?.code, answers.b?.code]).toEqual([expect.stringContaining("in one run: a, b"), 0, 0]);
  });

  it("that cannot merge is over, with a word, and who waits has lost nothing", async () => {
    for (const name of ["a", "b"]) {
      await take(name);
      write(name, { [`${name}.txt`]: `${name}\n` });
    }
    const release = await hold();
    const [a, b] = ["a", "b"].map((name) => start(copy(name), "land", `from ${name}`)) as [Started, Started];
    for (const name of ["a", "b"]) await waits(name);
    b.child.kill("SIGSTOP"); // so that a leads
    rmSync(join(copy("a"), "scripts"), { recursive: true });
    release();
    const over = await a.done;
    expect([over.code, over.out, titles()]).toEqual([
      1,
      expect.stringContaining("worktrees/a/scripts/queue, which this runs from, is gone"),
      ["start"],
    ]);
    b.child.kill("SIGCONT");
    const rest = await b.done;
    expect([rest.code, rest.out, titles()]).toEqual([0, expect.stringContaining("landed on queue"), ["from b", "start"]]);
  });

  it("lands those that wait together, a commit each", async () => {
    const answers = await together({ a: { "a.txt": "a\n" }, b: { "b.txt": "b\n" }, c: { "c.txt": "c\n" } });
    expect(Object.values(answers).map((a) => a.code)).toEqual([0, 0, 0]);
    expect(titles().sort()).toEqual(["from a", "from b", "from c", "start"]);
    expect(answers.a?.out).toContain("in one run with");
    expect(runs()).toEqual([""]);
    for (const name of ["a", "b", "c"]) expect(existsSync(join(copy(name), "a.txt")) && existsSync(join(copy(name), "c.txt"))).toBe(true);
  });

  it("tells the one that makes it red, and lands the others", async () => {
    const answers = await together({ a: { "a.txt": "a\n" }, guilty: { "guilty.txt": "BAD\n" }, c: { "c.txt": "c\n" } });
    expect([answers.a?.code, answers.guilty?.code, answers.c?.code]).toEqual([0, 1, 0]);
    expect(answers.guilty?.out).toContain("Without yours these are green");
    expect(answers.guilty?.out).toContain("wrong: bad guilty.txt"); // its own log, not that of the run after it
    expect(titles().sort()).toEqual(["from a", "from c", "start"]);
  });

  it("of one that ends it before the others are asked, asks every leg again without that one, and finds the next", async () => {
    const answers = await together({ early: { "early.txt": "EARLY\n" }, b: { "b.txt": "b\n" }, hidden: { "hidden.txt": "BAD\n" } });
    expect([answers.early?.code, answers.b?.code, answers.hidden?.code]).toEqual([1, 0, 1]);
    expect(answers.early?.out).toContain("green without it:\n  early\n---");
    expect(answers.hidden?.out).toContain("green without it:\n  toy: bad hidden.txt\n---");
    expect(says(answers)).not.toContain("each runs alone");
    expect(titles()).toEqual(["from b", "start"]);
    // All; what is red of the branch, which nobody has asked yet, and without the first; all; the same for the second.
    expect(runs()).toEqual(["", "early", "early", "", "toy", "toy", ""]);
  });

  it("with two that are red in one leg tells each its own", async () => {
    const answers = await together({ one: { "first.txt": "BAD\n" }, b: { "b.txt": "b\n" }, two: { "second.txt": "BAD\n" } });
    expect([answers.one?.code, answers.b?.code, answers.two?.code]).toEqual([1, 0, 1]);
    expect(answers.one?.out).toContain("green without it:\n  toy: bad first.txt\n---");
    expect(answers.two?.out).toContain("green without it:\n  toy: bad second.txt\n---");
    expect(says(answers)).not.toContain("each runs alone");
  });

  it("tells the one whose files alone ask for the leg that is red", async () => {
    const answers = await together({ a: { "a.txt": "a\n" }, b: { "far.txt": "FAR\n" } });
    expect([answers.a?.code, answers.b?.code]).toEqual([0, 1]);
    expect(says(answers)).not.toContain("each runs alone");
  });

  it("does not tell the one whose files alone ask for the leg, where another has made it red", async () => {
    const answers = await together({ b: { "far.txt": "fine\n" }, near: { "near.txt": "FAR\n" } });
    expect([answers.b?.code, answers.near?.code]).toEqual([0, 1]);
    expect(answers.near?.out).toContain("green without it:\n  far");
    expect(says(answers).match(/without .*\?/g)).toEqual(["without b?", "without near?"]);
  });

  it("asks first the one whose program the judge names", async () => {
    const judged = await together({
      a: { "a.txt": "a\n" },
      b: { "b.txt": "b\n" },
      guilty: { "src/corpus/f01-records/main.slg": "WRONG\n", "libs/core.slg": "good\n" },
    });
    expect(judged.guilty?.out).toContain("corpus: f01-records on cpp");
    expect(says(judged).match(/without .*\?/g)).toEqual(["without guilty?"]);
  });

  it("asks first the one whose file a log names, where no test is red", async () => {
    const linted = await together({ a: { "a.txt": "a\n" }, b: { "b.txt": "b\n" }, early: { "layout.txt": "EARLY\n" } });
    expect(says(linted).match(/without .*\?/g)).toEqual(["without early?"]);
  });

  it("of two that merge and do not compile together tells the one the compiler points at, and where", async () => {
    const answers = await together({ left: { "left.txt": "LEFT\n" }, b: { "b.txt": "b\n" }, right: { "right.txt": "RIGHT\n" } });
    expect([answers.left?.code, answers.b?.code, answers.right?.code]).toEqual([0, 0, 1]);
    expect(says(answers).match(/without .*\?/g)).toEqual(["without right?"]);
    expect(answers.right?.out).toContain("\nat right.txt:1\n");
  });

  it("goes by the files as they were handed in, also when its team mends it in the middle", async () => {
    mkdirSync(join(home, "tmp/queue"), { recursive: true });
    writeFileSync(join(home, "tmp/queue/hold"), "");
    const answers = together({ a: { "a.txt": "a\n" }, c: { "c.txt": "c\n" }, guilty: { "g.txt": "BAD\n" } }); // so short a name leads nobody to it
    await until(() => existsSync(join(home, "tmp/queue/runs")));
    write("guilty", { "g.txt": "mended\n" });
    rmSync(join(home, "tmp/queue/hold"));
    const { a, guilty, c } = await answers;
    expect([a?.code, guilty?.code, c?.code]).toEqual([0, 1, 0]);
    expect(guilty?.out).toContain("toy: bad g.txt");
    expect((await land("guilty")).code).toBe(0);
  });

  it("does not blame one for what goes with another whose team ends its landing meanwhile", async () => {
    mkdirSync(join(home, "tmp/queue"), { recursive: true });
    await together({ first: { "first.txt": "first\n" } }); // what the branch itself has is known then
    for (const name of ["a", "b", "e"]) await take(name);
    write("a", { "a.txt": "a\n" });
    write("b", { "b.txt": "BAD\n" });
    write("e", { "e.txt": "e\n" });
    const before = runs().length;
    writeFileSync(join(home, "tmp/queue/hold"), String(before + 1));
    const c = together({ c: { "c.txt": "c\n" } });
    await until(() => runs().length > before);
    const a = land("a");
    await waits("a");
    const e = land("e");
    await waits("e");
    const b = start(copy("b"), "land", "from b");
    await waits("b");
    writeFileSync(join(home, "tmp/queue/hold"), String(before + 2));
    await c;
    await until(() => runs().length > before + 1); // a, e and b in one run
    b.child.kill("SIGKILL");
    await take("d");
    write("d", { "d.txt": "d\n" });
    const d = land("d"); // which takes the ticket of a dead one away
    await until(() => !existsSync(join(home, "tmp/queue/tickets/b.json")));
    rmSync(join(home, "tmp/queue/hold"));
    expect([(await a).code, (await e).code, (await d).code]).toEqual([0, 0, 0]);
    expect(titles()).toEqual(["from d", "from e", "from a", "from c", "from first", "start"]);
  });

  it("begins with the one that has waited longest, whoever leads it", async () => {
    const answers = await together({ z: { "base.txt": "Z\n" }, a: { "base.txt": "A\n" }, b: { "b.txt": "b\n" } });
    expect([answers.z?.code, answers.a?.code, answers.b?.code]).toEqual([0, 1, 0]);
    expect(titles()).toEqual(["from b", "from z", "start"]);
  });

  it("takes eight along, and the ninth comes next", async () => {
    const nine = Object.fromEntries([..."abcdefghi"].map((name) => [name, { [`${name}.txt`]: "good\n" }]));
    const answers = await together(nine);
    expect(Object.values(answers).map((a) => a.code)).toEqual(Array(9).fill(0));
    expect(says(answers)).toContain("in one run: a, b, c, d, e, f, g, h\n");
    expect(runs()).toEqual(["", ""]);
  });

  it("leaves out one that is red in seconds before it costs the others anything", async () => {
    const answers = await together({ a: { "a.txt": "a\n" }, ugly: { "ugly.txt": "UGLY\n" } });
    expect([answers.a?.code, answers.ugly?.code]).toEqual([0, 1]);
    expect(titles()).toEqual(["from a", "start"]);
  });

  it("of two that are red only together lands the first", async () => {
    const answers = await together({ one: { "one.txt": "ONE\n" }, two: { "two.txt": "TWO\n" } });
    expect([answers.one?.code, answers.two?.code].sort()).toEqual([0, 1]);
    expect(titles()).toHaveLength(2);
  });

  it("goes on with the next leader when one is killed, and ends what that one had started", async () => {
    await take("slow");
    writeFileSync(join(copy("slow"), "slow.txt"), "SLOW\n");
    const killed = start(copy("slow"), "land", "never");
    const pidOf = join(home, "tmp/queue/slow");
    await until(() => existsSync(pidOf) && read(pidOf) !== "");
    const sleeper = Number(read(pidOf));
    await take("a");
    writeFileSync(join(copy("a"), "a.txt"), "a\n");
    const landing = land("a");
    await Bun.sleep(500);
    killed.child.kill("SIGKILL");
    expect((await landing).code).toBe(0);
    expect(titles()).toEqual(["from a", "start"]);
    expect(() => process.kill(sleeper, 0)).toThrow();
  });
});
