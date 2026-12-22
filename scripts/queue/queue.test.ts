// The queue on a toy repository, whose `bin/check` keeps the contract of the real one: --fix, --quick, --result.
import { afterAll, beforeEach, describe, expect, it } from "bun:test";
import { chmodSync, cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { ROOT } from "../lib/files.ts";
import { withoutGit } from "./git.ts";
import { home as homeOf, isCopy } from "./home.ts";
import { refusal } from "./queue.ts";

const all = mkdtempSync(join(tmpdir(), "queue-"));
afterAll(() => rmSync(all, { recursive: true, force: true }));

/** Two spaces are a layout to mend. BAD is red, UGLY already in the quick part, ONE and TWO only together; SLOW takes for ever.
 * Leg far is asked for changes of far.txt only, and when nobody says what changes. */
const CHECK = `#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
fix= quick= result= changed=
while [ $# -gt 0 ]; do case $1 in --fix) fix=1 ;; --quick) quick=1 ;; --result) result=$2; shift ;; --changed) changed=$2; cp "$2" ../changed; shift ;; --known) cp "$2" ../known; shift ;; esac; shift; done
[ -z "$fix" ] || sed -i 's/  */ /g' *.txt
word() { grep -l "$1" *.txt || true; }
[ -z "$(word STOP)" ] || { echo "no space left"; exit 1; }
red=()
for f in $(word UGLY); do red+=("ugly $f"); done
if [ -z "$quick" ]; then
  echo "run" >> ../runs
  for f in $(word BAD); do red+=("bad $f"); done
  for f in pocs/*/; do mkdir -p "$f/tmp"; echo "built" > "$f/tmp/x"; done
  [ -z "$(word ONE)" ] || [ -z "$(word TWO)" ] || red+=("one and two")
  [ -z "$(word SLOW)" ] || { sleep 300 & echo $! > ../slow; wait; }
fi
mkdir -p tmp
asked='"toy"' far=
if [ -z "$changed" ] || grep -qx far.txt "$changed"; then
  asked='"toy", "far"'
  ! grep -qs FAR far.txt || far=', {"leg": "far", "failed": [], "log": "'"$PWD/tmp/log"'"}'
fi
{ [ \${#red[@]} -eq 0 ] || printf 'wrong: %s\\n' "\${red[@]}"; } | tee tmp/log
failed=$( { [ \${#red[@]} -eq 0 ] || printf '"%s",' "\${red[@]}"; } | sed 's/,$//')
reds=
[ -z "$failed" ] || reds=', {"leg": "toy", "failed": ['"$failed"'], "log": "'"$PWD/tmp/log"'"}'
reds=$reds$far
echo '{"asked": ['"$asked"'], "red": ['"\${reds#, }"'], "flaky": ['"$([ -z "$(word FLAKY)" ] || echo '"x::y a_test"')"']}' > "$result"
[ -z "$reds" ]
`;

let home = "";
let n = 0;
const env = {
  ...withoutGit(),
  GIT_AUTHOR_NAME: "a",
  GIT_AUTHOR_EMAIL: "a@example.com",
  GIT_COMMITTER_NAME: "a",
  GIT_COMMITTER_EMAIL: "a@example.com",
};
const git = (...args: string[]): string =>
  Bun.spawnSync(["git", ...args], { cwd: home, env })
    .stdout.toString()
    .trim();
const copy = (name: string): string => join(home, "tmp/copies", name);
const read = (file: string): string => readFileSync(file, "utf8");
const onBranch = (file: string): string => git("show", `queue:${file}`);
const titles = (): string[] => git("log", "--format=%s", "queue").split("\n");

async function until(what: () => boolean): Promise<void> {
  for (const end = Date.now() + 60_000; !what(); await Bun.sleep(20)) if (Date.now() > end) throw new Error(`never: ${what}`);
}

/** Runs a command of the toy repository, or of a copy of it. */
function start(folder: string, command: string, ...args: string[]) {
  const child = Bun.spawn([join(folder, "bin", command), ...args], { cwd: folder, env, stdout: "pipe", stderr: "pipe" });
  const answer = Promise.all([child.exited, new Response(child.stdout).text(), new Response(child.stderr).text()]);
  return { child, done: answer.then(([code, out, err]) => ({ code, out: out + err })) };
}
const take = (name: string) => start(home, "take", name).done;
const land = (name: string, message = `from ${name}`) => start(copy(name), "land", message).done;

/** Copies with one file each, handed in while a lock of our own holds the queue, so that they meet in one run. */
async function together(files: Record<string, Record<string, string>>) {
  for (const [name, own] of Object.entries(files)) {
    if (!existsSync(copy(name))) await take(name);
    for (const [file, text] of Object.entries(own)) writeFileSync(join(copy(name), file), text);
  }
  const lock = join(home, "tmp/queue/lock");
  mkdirSync(join(home, "tmp/queue"), { recursive: true });
  const holder = Bun.spawn([
    "bun",
    "-e",
    `await (await import(${JSON.stringify(join(ROOT, "scripts/lib/lock.ts"))})).tryLock(process.argv[1]); await Bun.sleep(1e6)`,
    lock,
  ]);
  await until(() => existsSync(lock));
  const answers = Object.keys(files).map(async (name) => ({ name, ...(await land(name)) }));
  for (const name of Object.keys(files)) await until(() => existsSync(join(home, `tmp/queue/tickets/${name}.json`)));
  holder.kill();
  return Object.fromEntries((await Promise.all(answers)).map((a) => [a.name, a]));
}

beforeEach(async () => {
  home = join(all, String(n++));
  mkdirSync(join(home, "bin"), { recursive: true });
  for (const file of ["bin/take", "bin/land", "scripts/queue", "scripts/tidy.ts", "scripts/gate/again.ts", "scripts/lib"])
    cpSync(join(ROOT, file), join(home, file), { recursive: true });
  writeFileSync(join(home, "bin/check"), CHECK);
  chmodSync(join(home, "bin/check"), 0o755);
  writeFileSync(join(home, ".gitignore"), "tmp/\n");
  writeFileSync(join(home, "base.txt"), "1\n2\n3\n4\n5\n");
  git("init", "-q", "-b", "main");
  git("add", "-A");
  git("commit", "-qm", "start");
});

describe("a landing", () => {
  it("is one commit on the branch, and the checkout of the repository stays as it is", async () => {
    const [head, made] = [git("rev-parse", "HEAD"), await take("a")];
    expect(made.out).toContain("made: tmp/copies/a");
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

  it("finds no folder that one before it left behind with nothing but what was built there", async () => {
    await take("a");
    await take("b");
    mkdirSync(join(copy("a"), "pocs/new"), { recursive: true });
    writeFileSync(join(copy("a"), "pocs/new/a.txt"), "a\n");
    writeFileSync(join(copy("a"), "a.txt"), "BAD\n");
    expect((await land("a")).code).toBe(1);
    expect(existsSync(join(home, "tmp/queue/ground/pocs/new/tmp/x"))).toBe(true);
    writeFileSync(join(copy("b"), "b.txt"), "b\n");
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

  it("is shown the logs of what is newly red, not of what was red before", () => {
    const red = ["old", "new"].map((leg) => {
      const log = join(home, `${leg}.log`);
      writeFileSync(log, `why ${leg} is red\n`);
      return { leg, failed: ["x"], log };
    });
    const says = refusal(["new: x"], red);
    expect([says.includes("why new is red"), says.includes("why old is red")]).toEqual([true, false]);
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

  it("of nothing says so", async () => {
    await take("a");
    expect(await land("a")).toMatchObject({ code: 1, out: expect.stringContaining("nothing to land") });
  });

  it("needs a copy, and a branch nobody has checked out", async () => {
    expect((await start(home, "land", "x").done).out).toContain("bin/take <name> makes a copy");
    git("config", "queue.branch", "main");
    expect((await take("a")).out).toContain("main is checked out");
  });
});

describe("a copy", () => {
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

  it("may lie elsewhere, under any name of a folder, and is found again by its own", async () => {
    const elsewhere = join(all, `elsewhere-${n}`, "tree");
    expect((await start(home, "take", "a", elsewhere).done).code).toBe(0);
    expect(existsSync(copy("a"))).toBe(false);
    writeFileSync(join(elsewhere, "a.txt"), "a\n");
    expect((await start(elsewhere, "land", "from elsewhere").done).code).toBe(0);
    await together({ b: { "b.txt": "b\n" } });
    expect((await take("a")).code).toBe(0);
    expect(read(join(elsewhere, "b.txt"))).toBe("b\n");
    expect((await start(home, "take", "a", join(all, "third")).done).out).toContain(`the copy a lies in ${elsewhere}`);
  });

  it("is tried as a landing would check it: with what others landed, and as it is itself", async () => {
    await together({ a: { "a.txt": "a\n" }, b: { "b.txt": "b\n" } });
    writeFileSync(join(copy("b"), "b.txt"), "b2\n");
    writeFileSync(join(copy("a"), "a.txt"), "a2\n");
    await land("a", "more");
    expect([isCopy(copy("b")), isCopy(home)]).toEqual([true, false]);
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

describe("one run", () => {
  it("lands those that wait together, a commit each", async () => {
    const answers = await together({ a: { "a.txt": "a\n" }, b: { "b.txt": "b\n" }, c: { "c.txt": "c\n" } });
    expect(Object.values(answers).map((a) => a.code)).toEqual([0, 0, 0]);
    expect(titles().sort()).toEqual(["from a", "from b", "from c", "start"]);
    expect(answers.a?.out).toContain("in one run with");
    expect(read(join(home, "tmp/queue/runs")).split("\n").filter(Boolean)).toHaveLength(1);
    for (const name of ["a", "b", "c"]) expect(existsSync(join(copy(name), "a.txt")) && existsSync(join(copy(name), "c.txt"))).toBe(true);
  });

  it("tells the one that makes it red, and lands the others", async () => {
    const answers = await together({ a: { "a.txt": "a\n" }, guilty: { "guilty.txt": "BAD\n" }, c: { "c.txt": "c\n" } });
    expect([answers.a?.code, answers.guilty?.code, answers.c?.code]).toEqual([0, 1, 0]);
    expect(answers.guilty?.out).toContain("Without your copy these are green");
    expect(answers.guilty?.out).toContain("wrong: bad guilty.txt"); // its own log, not that of the run after it
    expect(titles().sort()).toEqual(["from a", "from c", "start"]);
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
