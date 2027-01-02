// The queue that asks GitHub: the toy repository with an `origin` in a folder and a `gh` that runs its `bin/check` as the jobs
// of ci.yml would, a job a leg, on the files that were pushed.
import { beforeEach, describe, expect, it } from "bun:test";
import { chmodSync, existsSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { ROOT } from "../lib/files.ts";
import { copy, env, git, hold, home, land, onBranch, read, runs, start, take, titles, together, toys, until, waits, write } from "./toy.ts";

/**
 * Files in its folder make it do otherwise: `dead` is what each question is answered with, `hangs` runs that do not end, from the
 * number in it on,
 * `mute` jobs that are red and say nothing, `pull` a pull request that waits for a machine, `elsewhere` one of another repository,
 * `line` runs that have no machine yet, `slow` lets it think about whether it is there at all as long as it stands, `refuses` how many questions about a run get what other answer. Leg toy comes in two parts.
 */
const GH = `#!/usr/bin/env bun
import { appendFileSync, existsSync, mkdirSync, readFileSync, renameSync, rmdirSync, writeFileSync, rmSync } from "node:fs";
import { told } from ${JSON.stringify(join(ROOT, "scripts/gate/told.ts"))};
const [dir, args] = [process.env.FAKE, process.argv.slice(2)];
const has = (name) => existsSync(dir + "/" + name);
if (has("slow") && args.at(-1) === "repos/{owner}/{repo}") {
  writeFileSync(dir + "/thinks", "");
  while (has("slow")) Bun.sleepSync(10);
  process.on("exit", () => rmSync(dir + "/thinks", { force: true }));
}
// One at a time: each reads the runs there are and writes them back, and the queue asks about several at once.
for (;;) {
  try {
    mkdirSync(dir + "/busy");
    break;
  } catch {
    Bun.sleepSync(5);
  }
}
process.on("exit", () => rmdirSync(dir + "/busy"));
const file = dir + "/runs.json";
const runs = existsSync(file) ? JSON.parse(readFileSync(file, "utf8")) : [];
const save = () => { writeFileSync(file + process.pid, JSON.stringify(runs)); renameSync(file + process.pid, file); };
const url = args.find((a) => /^(repos|orgs)[/]/.test(a)) ?? "";
appendFileSync(dir + "/asked", args.join(" ") + "\\n");
if (has("dead")) { console.error(readFileSync(dir + "/dead", "utf8")); process.exit(1); }
if (args[0] !== "pr" && has("spent") && Date.now() < 1000 * Number(readFileSync(dir + "/spent", "utf8"))) { // the time of new questions, in seconds
  if (url === "repos/{owner}/{repo}") console.log("HTTP/2.0 403 Forbidden\\r\\nX-Ratelimit-Remaining: 0\\r\\nX-Ratelimit-Reset: " + readFileSync(dir + "/spent", "utf8") + "\\r\\n");
  console.error("gh: API rate limit exceeded for user ID 1. (HTTP 403)");
  process.exit(1);
}
if (process.env.GH_REPO !== "ana/toy") { console.error("failed to run git"); process.exit(1); }
if (has("refuses") && /[/]runs[/][0-9]+([/](jobs|artifacts)[?].*)?$/.test(url)) {
  const { times, says } = JSON.parse(readFileSync(dir + "/refuses", "utf8"));
  if (times > 0) {
    writeFileSync(dir + "/refuses", JSON.stringify({ times: times - 1, says }));
    console.error("gh: " + says);
    process.exit(1);
  }
}
const run = (id) => runs.find((r) => String(r.id) === String(id));
const say = (value) => console.log("HTTP/2.0 200 OK\\r\\n\\r\\n" + JSON.stringify(value));
/** What the jobs of a run say, once. */
const jobsOf = (r) => {
  if (r.jobs) return r.jobs;
  const at = dir + "/x" + r.id + "/tree";
  mkdirSync(at, { recursive: true });
  Bun.spawnSync(["bash", "-c", "git --git-dir=" + dir + "/origin archive " + r.head_sha + " | tar x -C " + at]);
  r.jobs = r.legs.flatMap((leg) => {
    const fix = leg === "corpus" ? ["--fix"] : [];
    const ended = Bun.spawnSync(["bin/check", leg, ...fix, "--result", "said.json"], { cwd: at, env: { ...process.env, ON_GITHUB: "1" } });
    const says = has("mute") || !existsSync(at + "/said.json") ? undefined : told(at + "/said.json", at);
    const parts = leg === "toy" && says?.red[0] ? [0, 1] : [undefined];
    return parts.flatMap((part) => {
      const name = part === undefined ? leg : leg + "." + (part + 1) + "of2";
      if (part === undefined) return [{ name, red: ended.exitCode !== 0, says }];
      const [only] = says.red;
      const failed = only.failed.filter((_, i) => i % 2 === part);
      return [{ name, red: failed.length > 0, says: failed.length > 0 ? { ...says, red: [{ ...only, leg: name, failed }] } : undefined }];
    });
  });
  Object.assign(r, { status: "completed", conclusion: r.jobs.some((j) => j.red) ? "failure" : "success" });
  save();
  return r.jobs;
};
if (args[0] === "pr") console.log("7");
else if (args[0] === "run" && args[1] === "download") {
  for (const { name, says } of run(args[2]).jobs.filter((j) => j.says)) {
    const to = args[4] + "/told " + name;
    mkdirSync(to);
    writeFileSync(to + "/told.json", JSON.stringify(says));
  }
} else if (has("elsewhere") && url.startsWith("orgs/")) say([{ full_name: "ana/secret", pushed_at: new Date().toISOString() }]);
else if (url.startsWith("repos/ana/secret/")) {
  const waits = { id: 9, name: "a", status: "queued", conclusion: null, created_at: new Date(Date.now() - 3600_000).toISOString(), html_url: "" };
  say(url.includes("/jobs?") ? { jobs: [waits] } : { workflow_runs: [waits] });
} else if (url.startsWith("orgs/")) { console.error("gh: Not Found (HTTP 404)"); process.exit(1); }
else if (url.endsWith("/dispatches")) {
  const input = (name) => args.find((a) => a.startsWith(name + "=")).slice(name.length + 1);
  const ref = input("ref");
  const sha = Bun.spawnSync(["git", "--git-dir=" + dir + "/origin", "rev-parse", "refs/heads/" + ref]).stdout.toString().trim();
  const id = 100 + runs.length;
  runs.unshift({ id, head_branch: ref, head_sha: sha, status: "in_progress", conclusion: null, html_url: "https://ci/" + id, legs: input("inputs[legs]").split(" ") });
  save();
} else if (url.includes("/runs?")) {
  const pull = { id: 1, head_branch: "feat", head_sha: "0", status: "in_progress", conclusion: null, html_url: "" };
  say({ workflow_runs: has("pull") ? [pull, ...runs] : runs });
} else if (url.endsWith("/cancel")) { Object.assign(run(url.split("/").at(-2)), { status: "completed", conclusion: "cancelled" }); save(); }
else if (url.includes("/artifacts?")) say({ total_count: run(url.split("/").at(-2)).jobs.filter((j) => j.says).length });
else if (url.includes("/jobs?")) {
  const id = url.split("/").at(-2);
  // As GitHub has said it of a job that was over.
  const scope = { id: 1, name: "scope", status: "in_progress", conclusion: "success", created_at: "2026-01-01T00:00:00Z", html_url: "" };
  const job = (name, conclusion, status = "completed") => ({ id: 1, name, status, conclusion, created_at: "2026-01-01T00:00:00Z", html_url: "" });
  if (id === "1") say({ jobs: [job("a", null, "queued")] });
  else if (has("line")) say({ jobs: [job("scope", null, "queued")] });
  else if (has("hangs") && Number(id) >= Number(readFileSync(dir + "/hangs", "utf8"))) say({ jobs: [scope, job("toy", null, "in_progress")] });
  else {
    const all = jobsOf(run(id));
    const end = all.some((j) => j.red) ? "failure" : "success";
    say({ jobs: [scope, ...all.map((j) => job(j.name, j.red ? "failure" : "success")), job("check", end)] });
  }
} else if (/[/]runs[/][0-9]+$/.test(url)) say(run(url.split("/").at(-1)));
else if (url === "repos/{owner}/{repo}") say({});
else { console.error("gh: what is " + args.join(" ")); process.exit(1); }
`;

toys();

const fake = (): string => join(home, "tmp/fake");
const has = (name: string, text = ""): void => writeFileSync(join(fake(), name), text);
const asked = (): string => (existsSync(join(fake(), "asked")) ? read(join(fake(), "asked")) : "");
type Ran = { head_branch: string; head_sha: string; legs: string[]; conclusion: string };
/** The runs there were, the first first. */
const ran = (): Ran[] => (existsSync(join(fake(), "runs.json")) ? (JSON.parse(read(join(fake(), "runs.json"))) as Ran[]).toReversed() : []);
/** What is published now. */
const branches = (): string[] => git(`--git-dir=${fake()}/origin`, "for-each-ref", "--format=%(refname:short)").split("\n");
const status = async (): Promise<string> => (await start(home, "land", "--status").done).out;
/** Whether the gate was asked on this machine for more than what takes seconds. */
const wasAskedHere = (): boolean => existsSync(join(home, "tmp/queue/runs"));

beforeEach(() => {
  mkdirSync(join(fake(), "bin"), { recursive: true });
  writeFileSync(join(fake(), "bin/gh"), GH);
  chmodSync(join(fake(), "bin/gh"), 0o755);
  git("init", "-q", "--bare", join(fake(), "origin"));
  git("remote", "add", "origin", "https://github.com/ana/toy.git");
  git("config", `url.${join(fake(), "origin")}.insteadOf`, "https://github.com/ana/toy.git");
  git("push", "-q", "origin", "main");
  git("config", "queue.where", "github");
  Object.assign(env, { FAKE: fake(), PATH: `${fake()}/bin:${process.env.PATH}`, GH_POLL_MS: "1000" });
});

describe("a landing that GitHub checks", () => {
  it("is asked there as the tools have mended it here, lands as that very tree, and leaves nothing behind", async () => {
    const { a, b } = await together({ a: { "a.txt": "a  a\n" }, b: { "b.txt": "FLAKY\n" } });
    expect([a?.code, b?.code, titles()]).toEqual([0, 0, ["from b", "from a", "start"]]);
    const [run, ...more] = ran();
    expect([run?.legs, more, wasAskedHere()]).toEqual([["early", "toy", "corpus", "printed"], [], false]);
    expect(git("rev-parse", `${run?.head_sha}^{tree}`)).toBe(git("rev-parse", "queue^{tree}"));
    expect([onBranch("a.txt"), git("rev-parse", `${run?.head_sha}^`)]).toEqual(["a a", git("rev-parse", "main")]);
    expect([branches(), read(join(home, "tmp/queue/remembered"))]).toEqual([["main"], "early toy corpus printed\n"]);
    expect(`${a?.out}${b?.out}`).toContain("a, b on GitHub: https://ci/100\n");
    expect(b?.out).toContain("green only when repeated: x::y a_test\n");
    expect(asked()).toContain(
      "ref=try/queue -f inputs[scratch]=false -f inputs[legs]=early toy corpus printed -f inputs[verdicts]=refs/pull/7/merge",
    );
  }, 60_000);

  it("that is red there is told so with the log of the job, and the branch by itself is asked there once", async () => {
    await take("a");
    write("a", { "a.txt": "BAD\n", "b.txt": "BAD\n" });
    const { code, out } = await land("a");
    expect([code, titles(), branches()]).toEqual([1, ["start"], ["main"]]);
    expect(out).toContain("red with your change and green without it:\n  toy: bad a.txt\n  toy: bad b.txt\n");
    expect(out).toContain("wrong: bad a.txt");
    expect(ran().map((r) => r.legs.join(" "))).toEqual(["early toy corpus printed", "toy"]);
    expect((await land("a")).code).toBe(1);
    expect(ran()).toHaveLength(3);
  }, 60_000);

  it("is told of what is new without a question to the branch, though it is red too where nobody has asked that", async () => {
    await together({ first: { "first.txt": "first\n" } }); // no landing asks leg far for this
    const { a } = await together({ a: { "a.txt": "BAD\n", "far.txt": "FAR\n" } });
    expect([a?.code, ran().map((r) => r.legs.join(" "))]).toEqual([1, ["early toy corpus printed", "early toy corpus far printed"]]);
    expect(a?.out).toContain(
      "green without it:\n  toy: bad a.txt\nRed too, and nobody has asked whether it is without your change:\n  far\n---",
    );
    // Of several the one to blame is told as soon, and the others hear what is left once it is known.
    const { good, bad } = await together({ good: { "far.txt": "FAR\n" }, bad: { "bad.txt": "BAD\n" } });
    expect([good?.code, bad?.code, bad?.out.includes("toy: bad bad.txt")]).toEqual([1, 1, true]);
    expect(good?.out).toContain("green without it:\n  far\n---");
    const legs = ran().map((r) => `${r.head_branch} ${r.legs.join(" ")}`);
    expect(legs.slice(2)).toEqual([
      "try/queue early toy corpus far printed",
      "try/queue-1 toy",
      "try/queue-2 toy",
      "try/queue early toy corpus far printed",
      "try/queue far",
    ]);
  }, 60_000);

  it("builds nothing here as long as nothing is red there that a built toolchain mends, and then lands what was asked again", async () => {
    const built = () => (existsSync(join(home, "tmp/queue/built")) ? read(join(home, "tmp/queue/built")).length : 0);
    await take("a");
    write("a", { "a.src": "a\n", "a.gen": "A\n" });
    expect([(await land("a")).code, ran().length, built()]).toEqual([0, 1, 0]);
    write("a", { "a.src": "b\n" });
    expect([(await land("a")).code, ran().length, built(), onBranch("a.gen")]).toEqual([0, 3, 1, "B"]);
    expect(git("rev-parse", `${ran().at(-1)?.head_sha}^{tree}`)).toBe(git("rev-parse", "queue^{tree}"));
    // Red beside it, and what is red is not what was mended.
    const { good, bad } = await together({ good: { "b.src": "b\n" }, bad: { "bad.txt": "BAD\n" } });
    expect([good?.code, bad?.code, onBranch("b.gen")]).toEqual([0, 1, "B"]);
    expect(bad?.out).toContain("green without it:\n  toy: bad bad.txt\n---");
    expect(wasAskedHere()).toBe(false);
  }, 60_000);

  it("goes there under the name of its queue, where that has another", async () => {
    git("config", "queue.branch", "road/two");
    await take("a");
    write("a", { "a.txt": "a\n" });
    expect([(await land("a")).code, ran()[0]?.head_branch, branches()]).toEqual([0, "try/queue-road-two", ["main"]]);
  }, 60_000);

  it("is not blamed for what is red there on the branch itself, though it is green here", async () => {
    await together({ odd: { "odd.txt": "good\n" } });
    writeFileSync(join(home, "odd.txt"), "ODD\n");
    git("add", "odd.txt");
    git("commit", "-qm", "red there, past the queue");
    git("update-ref", "refs/heads/queue", "HEAD");
    await take("a");
    write("a", { "a.txt": "a\n" });
    const { code, out } = await land("a");
    expect([code, out]).toEqual([0, expect.stringContaining("red already: toy: odd odd.txt")]);
  }, 60_000);

  it("tells the one that makes it red, by leaving each out at the same time, and lands the others", async () => {
    const answers = await together({ a: { "a.txt": "a\n" }, guilty: { "guilty.txt": "BAD\n" }, c: { "c.txt": "c\n" } });
    expect([answers.a?.code, answers.guilty?.code, answers.c?.code]).toEqual([0, 1, 0]);
    expect(answers.guilty?.out).toContain("green without it:\n  toy: bad guilty.txt\n---");
    expect(answers.guilty?.out).toContain("Without yours these are green");
    expect(titles().sort()).toEqual(["from a", "from c", "start"]);
    // All; the branch, which nobody has asked yet; each of the three left out, the one that the failure names first; the others.
    expect(ran().map((r) => `${r.head_branch} ${r.legs.join(" ")}`)).toEqual([
      "try/queue early toy corpus printed",
      "try/queue toy",
      "try/queue-1 toy",
      "try/queue-2 toy",
      "try/queue-3 toy",
      "try/queue early toy corpus printed",
    ]);
    expect([branches(), wasAskedHere()]).toEqual([["main"], false]);
  }, 60_000);

  it("tells two that make it red each its own after one search", async () => {
    const answers = await together({
      one: { "first.txt": "BAD\n" },
      b: { "b.txt": "b\n" },
      two: { "second.txt": "BAD\n" },
      early: { "early.txt": "EARLY\n" },
    });
    expect([answers.one?.code, answers.b?.code, answers.two?.code, answers.early?.code]).toEqual([1, 0, 1, 1]);
    expect(answers.one?.out).toContain("green without it:\n  toy: bad first.txt\n---");
    expect(answers.two?.out).toContain("green without it:\n  toy: bad second.txt\n---");
    expect(answers.early?.out).toContain("green without it:\n  early\n---");
    expect(ran().filter((r) => r.head_branch === "try/queue")).toHaveLength(3);
  }, 60_000);

  it("of two that are red only together lands the first, and of two that do not build together the one that builds", async () => {
    const red = await together({ one: { "one.txt": "ONE\n" }, two: { "two.txt": "TWO\n" } });
    expect([red.one?.code, red.two?.code].sort()).toEqual([0, 1]);
    const { left, right } = await together({ left: { "left.txt": "LEFT\n" }, right: { "right.txt": "RIGHT\n" } });
    expect([left?.code, right?.code, right?.out.includes("\nat right.txt:1\n")]).toEqual([0, 1, true]);
  }, 60_000);

  it("takes out of a program's `refused` what its judges there took out, and is asked again as it lands", async () => {
    const [program, refused] = ["src/corpus/f01/main.slg", "src/corpus/f01/refused"];
    await together({ a: { [program]: "good\n", [refused]: "# why\nts E-X\ncpp E-X\n" } });
    const before = ran().length;
    expect((await together({ a: { [program]: "RUNS ts\n" } })).a?.code).toBe(0);
    expect([onBranch(refused), ran().length]).toEqual(["# why\ncpp E-X", before + 2]);
    expect(git("rev-parse", `${ran().at(-1)?.head_sha}^{tree}`)).toBe(git("rev-parse", "queue^{tree}"));
    expect((await together({ a: { [program]: "RUNS ts cpp\n" } })).a?.code).toBe(0);
    expect(git("ls-tree", "--name-only", "-r", "queue", "src")).toBe(program);
  }, 60_000);

  it("takes along how much a leg asked there, and what was green there counts as green with it", async () => {
    const numbers = "scripts/gate/asked/toy.txt";
    expect((await together({ a: { "one.txt": "COUNTS\n" } })).a?.code).toBe(0);
    expect(onBranch(numbers)).toBe("1 texts");
    expect(read(join(home, "tmp/queue/remembered")).split("\n")[0]).toBe("early toy corpus printed");
    expect((await together({ a: { "two.txt": "COUNTS\n" } })).a?.code).toBe(0);
    expect(onBranch(numbers)).toBe("2 texts");
    expect(git("rev-parse", `${ran().at(-1)?.head_sha}^{tree}`)).toBe(git("rev-parse", "queue^{tree}"));
  }, 60_000);

  it("with anything private in it goes nowhere: whoever brings it is told, and the others land", async () => {
    const answers = await together({ a: { "a.txt": "a\n" }, leak: { "key.txt": `token = ghp_${"a".repeat(36)}\n` } });
    expect([answers.a?.code, answers.leak?.code]).toEqual([0, 1]);
    expect(answers.leak?.out).toContain("key.txt:1: a key or a token");
    expect(answers.leak?.out).not.toContain("ghp_");
    expect(ran().map((r) => git(`--git-dir=${fake()}/origin`, "ls-tree", "--name-only", r.head_sha).includes("key.txt"))).toEqual([false]);
  }, 60_000);

  it("whose branch holds something private already is checked here", async () => {
    writeFileSync(join(home, "key.txt"), `token = ghp_${"a".repeat(36)}\n`);
    git("add", "key.txt");
    git("commit", "-qm", "past the queue");
    git("branch", "queue");
    await take("a");
    write("a", { "a.txt": "a\n" });
    const { code, out } = await land("a");
    expect([code, ran(), wasAskedHere()]).toEqual([0, [], true]);
    expect(out).toContain("checked here, for GitHub gave no answer: nothing was pushed, for this must not be published:\n  key.txt:1");
  }, 60_000);
});

describe("a landing that GitHub does not check", () => {
  for (const [what, message] of [
    ["is out of reach", "error connecting to api.github.com"],
    ["knows no login", "To get started with GitHub CLI, please run:  gh auth login"],
  ] as const)
    it(`for it ${what} is checked here, and that is said`, async () => {
      Object.assign(env, { GH_POLL_MS: "50" });
      has("dead", message);
      await take("a");
      write("a", { "a.txt": "BAD\n" });
      const { code, out } = await land("a");
      expect([code, out.includes("toy: bad a.txt"), branches()]).toEqual([1, true, ["main"]]);
      const why = `checked here, for GitHub gave no answer: gh pr list: ${message}`;
      expect(out).toContain(why);
      expect(read(join(home, "tmp/queue/logs/a.log"))).toContain(why);
      expect(await status()).toMatch(/^no run; GitHub gave no answer, and is asked again at \d\d:\d\d:\d\d: gh pr list: /);
      const before = asked();
      write("a", { "a.txt": "good\n" });
      expect([(await land("a")).code, asked()]).toEqual([0, before]); // and it is left alone for a while
    }, 60_000);

  for (const isAway of [false, true])
    it(`for the table of its legs cannot be read is checked here${isAway ? " while GitHub is out of reach too" : ", and GitHub is not left alone for that"}`, async () => {
      if (isAway) {
        has("dead", "error connecting to api.github.com");
        await together({ z: { "z.txt": "z\n" } });
      }
      await take("a");
      write("a", { "a.txt": "a\n", "scripts/gate/mends.ts": 'throw new Error("a leg twice");\n' });
      const { code, out } = await land("a");
      expect([code, wasAskedHere(), ran(), onBranch("a.txt")]).toEqual([0, true, [], "a"]);
      const why = isAway ? "GitHub gave no answer: " : "nobody can say what to ask GitHub: scripts/gate/mends.ts ends with 1: ";
      expect(out).toContain(`checked here, for ${why}`);
      expect((await status()).startsWith("no run; GitHub gave no answer")).toBe(isAway);
    }, 60_000);

  /** The questions of this hour are used up for so many seconds. */
  const spend = (seconds: number): void => has("spent", String(Math.ceil(Date.now() / 1000) + seconds));
  /** There has been a landing, and the legs took five minutes here. */
  const before = async (): Promise<void> => {
    await together({ z: { "z.txt": "z\n" } });
    const last = join(home, "tmp/queue/ground/tmp/gate/last");
    mkdirSync(last, { recursive: true });
    writeFileSync(join(last, "last-toy.json"), JSON.stringify({ files: {}, ms: 5 * 60_000 }));
  };

  it("for no questions are left is waited for where that is shorter, and who comes meanwhile is in the same run", async () => {
    await before();
    for (const name of ["a", "b"]) {
      await take(name);
      write(name, { [`${name}.txt`]: `${name}\n` });
    }
    spend(8);
    const a = land("a");
    const waiting =
      /^a in one run since \S+, waits for GitHub; GitHub gave no answer, and is asked again at \S+: GitHub's limit of questions /;
    for (let left = 100; left > 0 && !waiting.test(await status()); left--) await Bun.sleep(50);
    expect(await status()).toMatch(waiting);
    const b = land("b");
    expect([(await a).code, (await b).code, titles()]).toEqual([0, 0, ["from b", "from a", "from z", "start"]]);
    expect([ran().length, wasAskedHere()]).toEqual([2, false]);
  }, 60_000);

  it("for no questions are left is checked here where this machine is done sooner", async () => {
    await before();
    spend(600);
    await take("a");
    write("a", { "a.txt": "a\n" });
    const { code, out } = await land("a");
    expect([code, wasAskedHere(), ran()]).toEqual([0, true, [expect.anything()]]);
    expect(out).toMatch(/checked here, for GitHub gave no answer: GitHub's limit of questions for this login is used up until \S+\n/);
  }, 60_000);

  it("goes there when it answers again and much is left", async () => {
    await before();
    has("dead", "error connecting to api.github.com");
    await take("a");
    write("a", { "a.txt": "a\n" });
    writeFileSync(join(home, "tmp/queue/hold"), "1");
    const landing = land("a");
    await until(() => wasAskedHere());
    expect(await status()).toMatch(/^a in one run since \S+, on this machine; GitHub gave no answer, /);
    rmSync(join(fake(), "dead"));
    writeFileSync(join(home, "tmp/queue/github.json"), JSON.stringify({ why: "it is over", until: 0 }));
    const { code, out } = await landing;
    expect([code, ran().length, titles()]).toEqual([0, 2, ["from a", "from z", "start"]]);
    expect(out).toContain("GitHub answers again, and is asked what is not green yet\n");
  }, 60_000);

  it("does not end the next check when it answers again too late for the one before", async () => {
    await before();
    has("dead", "error connecting to api.github.com");
    for (const [name, text] of [
      ["a", "BAD\n"],
      ["b", "b\n"],
    ] as const) {
      await take(name);
      write(name, { [`${name}.txt`]: text });
    }
    const keep = (nth: number) => writeFileSync(join(home, "tmp/queue/hold"), String(nth));
    keep(1);
    const release = await hold();
    const both = ["a", "b"].map((name) => land(name));
    for (const name of ["a", "b"]) await waits(name);
    release();
    await until(() => wasAskedHere());
    has("slow");
    writeFileSync(join(home, "tmp/queue/github.json"), JSON.stringify({ why: "it is over", until: 0 }));
    await until(() => existsSync(join(fake(), "thinks")));
    keep(2);
    await until(() => runs().length > 1); // the one without a, or without b
    for (const name of ["dead", "slow"]) rmSync(join(fake(), name));
    await until(() => !existsSync(join(fake(), "thinks")));
    await Bun.sleep(1000); // whoever asked has heard it
    rmSync(join(home, "tmp/queue/hold"));
    const [a, b] = await Promise.all(both);
    expect(`${a?.out}${b?.out}`).not.toContain("stopped"); // whichever of them leads
    expect([a?.code, a?.out.includes("a.txt"), b?.code, b?.out]).toEqual([1, true, 0, expect.stringContaining("landed on queue")]);
  }, 60_000);

  it("for its run has no end is checked here, and that run is ended", async () => {
    Object.assign(env, { GH_POLL_MS: "50" });
    has("hangs");
    await take("a");
    write("a", { "a.txt": "a\n" });
    const { code, out } = await land("a");
    expect([code, wasAskedHere(), ran()[0]?.conclusion, branches()]).toEqual([0, true, "cancelled", ["main"]]);
    expect(out).toContain("no job has begun or ended in ");
  }, 60_000);

  it("for GitHub no longer knows its run is checked here, and that says which one", async () => {
    has("refuses", JSON.stringify({ times: 1000, says: "Not Found (HTTP 404)" }));
    await take("a");
    write("a", { "a.txt": "a\n" });
    const { code, out } = await land("a");
    expect([code, wasAskedHere(), branches()]).toEqual([0, true, ["main"]]);
    const why = "GitHub gave no answer: repos/{owner}/{repo}/actions/runs/100/jobs?per_page=100: Not Found (HTTP 404)";
    expect(out).toContain(why);
    expect(asked().split("/runs/100/jobs?").length - 1).toBe(4);
  }, 60_000);

  it("for a job is red without a word is checked here", async () => {
    has("mute");
    await take("a");
    write("a", { "odd.txt": "ODD\n" });
    const { code, out } = await land("a");
    expect([code, wasAskedHere(), out.includes("no word of what is wrong from toy (failure)")]).toEqual([0, true, true]);
  }, 60_000);

  it("gives way to a pull request that waits for a machine", async () => {
    has("pull");
    await take("a");
    write("a", { "a.txt": "a\n" });
    const landing = land("a");
    await until(() => asked().split("/runs/1/jobs?").length > 2);
    expect(branches()).toEqual(["main"]);
    expect(await status()).toMatch(/^a in one run since \S+, waits for machines since \S+: jobs of feat wait for a machine\n$/);
    rmSync(join(fake(), "pull"));
    const { code, out } = await landing;
    expect([code, out.includes("waiting: jobs of feat wait for a machine"), wasAskedHere()]).toEqual([0, true, false]);
    expect(out).not.toContain("no longer waiting");
  }, 60_000);

  it("gives way to those of other repositories for a while, stands in line then, and says which of the two without a name", async () => {
    Object.assign(env, { GH_POLL_MS: "300" });
    has("elsewhere");
    has("line");
    await take("a");
    write("a", { "a.txt": "a\n" });
    const landing = land("a");
    const why = "pull requests of other repositories wait for a machine";
    await until(() => asked().includes("secret/actions/runs/9/jobs?"));
    await until(() => read(join(home, "tmp/queue/run.json")).includes(why));
    expect(await status()).toMatch(new RegExp(`^a in one run since \\S+, waits for machines since \\S+: ${why}\n$`));
    await until(() => asked().includes("/runs/100/jobs?"));
    expect(await status()).toMatch(/^a in one run since \S+, waits for machines since \S+, on GitHub: https:\/\/ci\/100\n$/);
    has("hangs");
    rmSync(join(fake(), "line"));
    await until(() => !read(join(home, "tmp/queue/run.json")).includes("short"));
    expect(await status()).toMatch(/^a in one run since \S+, on GitHub: https:\/\/ci\/100\n$/);
    rmSync(join(fake(), "hangs"));
    const { code, out } = await landing;
    expect([code, wasAskedHere(), out.includes("secret")]).toEqual([0, false, false]);
    expect(out).toContain(`waiting: ${why}\nno longer waiting for pull requests, after `);
  }, 60_000);

  it("is checked here while machines are short, when that is sooner done and builds nothing", async () => {
    has("elsewhere");
    const legs = ["early", "toy", "corpus", "far"];
    const mends = (more: object) => `console.log(${JSON.stringify(JSON.stringify({ now: legs, built: ["printed"], ...more }))});\n`;
    const bare = [...legs, "printed"];
    await take("a");
    write("a", { "a.txt": "a\n", "scripts/gate/mends.ts": mends({ bare }) });
    const { code, out } = await land("a");
    expect([code, wasAskedHere(), ran(), onBranch("a.txt")]).toEqual([0, true, [], "a"]);
    expect(out).toContain("checked here, for that is sooner done than machines are free on GitHub: pull requests of other");

    // Not what takes long, nor what a toolchain is built for.
    Object.assign(env, { GH_POLL_MS: "50" });
    for (const [i, more] of [{ bare, seconds: { toy: 600 } }, { bare: legs }].entries()) {
      await take("a");
      write("a", { "a.txt": `${i}\n`, "scripts/gate/mends.ts": mends(more) });
      expect([(await land("a")).code, ran().length]).toEqual([0, i + 1]);
    }
  }, 60_000);
});

describe("bin/try in a worktree", () => {
  const tries = async (...args: string[]) => {
    const child = Bun.spawn([process.execPath, join(copy("a"), "scripts/try/run.ts"), "toy", ...args], {
      cwd: copy("a"),
      env,
      stdout: "pipe",
    });
    return { out: await new Response(child.stdout).text(), code: await child.exited };
  };
  const inCopy = (...args: string[]): string =>
    Bun.spawnSync(["git", ...args], { cwd: copy("a"), env })
      .stdout.toString()
      .trim();

  it("asks the files as they stand with what has landed, and with --commit that commit alone", async () => {
    await take("a");
    await together({ b: { "b.txt": "b\n" } });
    write("a", { "a.txt": "older\n" });
    inCopy("add", "-A");
    inCopy("commit", "-qm", "older");
    write("a", { "a.txt": "newer\n" });
    const files = (sha = "") => ["a.txt", "b.txt"].map((file) => git(`--git-dir=${fake()}/origin`, "show", `${sha}:${file}`));

    const only = await tries("--commit", "HEAD");
    const tried = ran().at(-1);
    expect([only.code, tried?.head_branch, files(tried?.head_sha)]).toEqual([0, "try/a", ["older", ""]]);
    expect(git(`--git-dir=${fake()}/origin`, "rev-parse", `${tried?.head_sha}^{tree}`)).toBe(inCopy("rev-parse", "HEAD^{tree}"));
    expect(only.out).toContain(`only ${inCopy("rev-parse", "HEAD").slice(0, 9)} is tried: the files here differ from it`);

    const standing = await tries();
    expect([standing.code, ran().at(-1)?.head_branch, files(ran().at(-1)?.head_sha)]).toEqual([0, "try/a", ["newer", "b"]]);
    expect(standing.out).not.toContain("is tried");
    write("a", { "a.txt": "older\n" });
    expect((await tries("--commit", "HEAD")).out).not.toContain("is tried");
    expect((await tries("--commit", "nothing")).code).toBe(1);
  }, 60_000);
});

describe("while GitHub is asked", () => {
  const hasBegun = () => !read(join(home, "tmp/queue/run.json")).includes("short");
  const isUp = () => until(() => branches().includes("try/queue") && asked().includes("/jobs?") && hasBegun());

  it("the status has the link, and who takes its landing back is left out", async () => {
    has("hangs");
    const run = together({ a: { "a.txt": "a\n" }, b: { "b.txt": "b\n" } });
    await isUp();
    expect(await status()).toMatch(/^a, b in one run since \S+, on GitHub: https:\/\/ci\/100\n$/);
    expect((await start(copy("b"), "land", "--withdraw").done).out).toContain("the run goes on for a");
    rmSync(join(fake(), "hangs"));
    const { a, b } = await run;
    expect([a?.code, b?.code, titles()]).toEqual([0, 1, ["from a", "start"]]);
    expect(git("ls-tree", "--name-only", ran().at(-1)?.head_sha ?? "")).not.toContain("b.txt");
  }, 60_000);

  it("a run goes on while no questions are left, and its answer counts", async () => {
    has("hangs");
    await take("a");
    write("a", { "a.txt": "a\n" });
    const landing = land("a");
    await isUp();
    has("spent", String(Math.ceil(Date.now() / 1000) + 5));
    rmSync(join(fake(), "hangs"));
    const { code, out } = await landing;
    expect([code, wasAskedHere(), ran().map((r) => r.conclusion)]).toEqual([0, false, ["success"]]);
    expect(out).toMatch(/used up until \S+: what runs there goes on, and is asked about then\n/);
  }, 60_000);

  for (const [what, times, says] of [
    ["that GitHub does not know at once by its number is asked about again", 2, "Not Found (HTTP 404)"],
    ["goes on while GitHub is out of order, and its answer counts", 6, "Bad Gateway (HTTP 502)"],
  ] as const)
    it(`a run ${what}`, async () => {
      has("refuses", JSON.stringify({ times, says }));
      await take("a");
      write("a", { "a.txt": "a\n" });
      const { code, out } = await land("a");
      expect([code, wasAskedHere(), ran().map((r) => r.conclusion)]).toEqual([0, false, ["success"]]);
      expect(out.includes(`jobs?per_page=100: ${says}: what runs there goes on, and is asked about again\n`)).toBe(times > 4);
    }, 60_000);

  it("a run that nobody waits for any more is ended", async () => {
    has("hangs");
    await take("a");
    write("a", { "a.txt": "a\n" });
    const landing = land("a");
    await isUp();
    await start(copy("a"), "land", "--withdraw").done;
    expect((await landing).out).toContain("withdrawn");
    await until(() => ran()[0]?.conclusion === "cancelled" && branches().length === 1);
    expect([titles(), wasAskedHere()]).toEqual([["start"], false]);
  }, 60_000);

  it("so is a question to the branch when nobody waits for its answer any more", async () => {
    has("hangs", "101");
    await take("a");
    write("a", { "a.txt": "BAD\n" });
    const landing = land("a");
    await until(() => asked().includes("/runs/101/jobs?"));
    expect((await start(copy("a"), "land", "--withdraw").done).out).toContain("withdrawn");
    const { out } = await landing;
    expect([out.includes("NOT landed"), ran().map((r) => r.conclusion), branches()]).toEqual([false, ["failure", "cancelled"], ["main"]]);
    expect([(await status()).split(";")[0], wasAskedHere()]).toEqual(["no run", false]);
    write("a", { "a.txt": "good\n" });
    rmSync(join(fake(), "hangs"));
    expect((await land("a")).code).toBe(0);
  }, 60_000);

  it("a leader that is told to end takes its run and its branch away, and what one that is killed leaves the next one does", async () => {
    has("hangs");
    for (const name of ["a", "b", "c"]) {
      await take(name);
      write(name, { [`${name}.txt`]: `${name}\n` });
    }
    const a = start(copy("a"), "land", "never");
    await isUp();
    a.child.kill("SIGTERM");
    expect([(await a.done).code, ran()[0]?.conclusion, branches()]).toEqual([130, "cancelled", ["main"]]);

    const b = start(copy("b"), "land", "never");
    await until(
      () =>
        ran().length === 2 &&
        existsSync(join(home, "tmp/queue/published.json")) &&
        read(join(home, "tmp/queue/published.json")).includes('"run"'),
    );
    const c = land("c");
    await waits("c");
    b.child.kill("SIGKILL");
    await b.done;
    expect(branches()).toEqual(["main", "try/queue"]);
    rmSync(join(fake(), "hangs"));
    expect([(await c).code, titles(), branches()]).toEqual([0, ["from c", "start"], ["main"]]);
    expect(ran().map((r) => r.conclusion)).toEqual(["cancelled", "cancelled", "success"]);
  }, 60_000);
});
