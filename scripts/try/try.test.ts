// bin/try against a repository in a folder and a `gh` that answers as GitHub does: a run is red when the work has BAD in it.
import { afterAll, beforeEach, describe, expect, it } from "bun:test";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { privateIn } from "../docs/private.ts";
import { ROOT } from "../lib/files.ts";
import { replace } from "./command.ts";
import { Git, tryRef } from "./git.ts";
import { machinesFor } from "./turn.ts";

const all = mkdtempSync(join(tmpdir(), "try-test-"));
afterAll(() => rmSync(all, { recursive: true, force: true }));

const GH = `#!/usr/bin/env bun
import { appendFileSync, existsSync, mkdirSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
const [dir, args] = [process.env.FAKE, process.argv.slice(2)];
const git = (...a) => { const r = Bun.spawnSync(["git", "--git-dir=" + dir + "/origin", ...a]); return r.exitCode === 0 ? r.stdout.toString().trim() : undefined; };
const file = dir + "/runs.json";
const runs = existsSync(file) ? JSON.parse(readFileSync(file, "utf8")) : [];
const save = () => { writeFileSync(file + process.pid, JSON.stringify(runs)); renameSync(file + process.pid, file); };
const url = args.find((a) => /^(repos|orgs)[/]/.test(a)) ?? "";
const tag = args.find((a) => a.startsWith("If-None-Match: "))?.slice(15);
appendFileSync(dir + "/asked", args.filter((a) => a !== "-i" && a !== "-H" && !a.startsWith("If-None-Match")).join(" ") + "\\n");
/** With its headers; to somebody who has just this answer, that there is no other. */
const say = (value) => {
  const text = JSON.stringify(value);
  const now = '"' + Bun.hash(text) + '"';
  if (tag === now) { appendFileSync(dir + "/unchanged", url + "\\n"); console.log("HTTP/2.0 304 Not Modified\\r\\n\\r\\n"); console.error("gh: HTTP 304"); process.exit(1); }
  console.log("HTTP/2.0 200 OK\\r\\nEtag: " + now + "\\r\\n\\r\\n" + text);
};
const slow = dir + "/slow"; // it takes its time
if (existsSync(slow)) Bun.sleepSync(Number(readFileSync(slow, "utf8")));
if (process.env.GH_REPO !== "ana/toy") { console.error("unable to expand placeholder in path: failed to run git"); process.exit(1); }
const lost = dir + "/lost";
if (existsSync(lost)) { rmSync(lost); console.error("gh: Bad Gateway (HTTP 502)"); process.exit(1); }
const young = dir + "/young"; // the run is not known by its number for a moment after it began
if (existsSync(young) && /[/]runs[/][0-9]+([/]jobs[?].*)?$/.test(url)) { rmSync(young); console.error("gh: Not Found (HTTP 404)"); process.exit(1); }
const spent = dir + "/spent"; // the hour's questions are used up, until somebody has asked when there are new ones: in a second or two
if (existsSync(spent)) {
  if (args.at(-1) === "repos/{owner}/{repo}") {
    const reset = Math.ceil(Date.now() / 1000) + 1;
    console.log("HTTP/2.0 403 Forbidden\\r\\nX-Ratelimit-Remaining: 0\\r\\nX-Ratelimit-Reset: " + reset + "\\r\\n");
    writeFileSync(dir + "/reset", String(reset));
    if (readFileSync(spent, "utf8") !== "for good") rmSync(spent);
  }
  console.error("gh: API rate limit exceeded for user ID 1. (HTTP 403)");
  process.exit(1);
}
if (args[0] === "pr") console.log("7");
else if (args[0] === "run") { // download <id> --name run --dir <dir>: what its command left, which has said its own text and has kept what it was to keep
  const [r, to] = [runs.find((r) => String(r.id) === args[2]), args.at(-1)];
  if (r.command.includes("never")) { console.error("no artifact matches any of the names or patterns provided"); process.exit(1); }
  writeFileSync(to + "/output", r.command + "\\n");
  if (!r.command.includes("sleep")) writeFileSync(to + "/code", String(/exit (\\d+)/.exec(r.command)?.[1] ?? 0) + "\\n");
  if (r.keep) { mkdirSync(to + "/kept"); writeFileSync(to + "/kept/" + r.keep, "kept"); }
}
else if (url.startsWith("orgs/")) {
  if (!existsSync(dir + "/elsewhere")) { console.error("gh: Not Found (HTTP 404)"); process.exit(1); }
  const repo = (full_name, hours) => ({ full_name, pushed_at: new Date(Date.now() - hours * 3_600_000).toISOString() });
  say([repo("ana/toy", 0), repo("ana/closed", 0), repo("ana/other", 0), repo("ana/asleep", 3)]);
} else if (url.startsWith("repos/ana/closed/")) { console.error("gh: Forbidden (HTTP 403)"); process.exit(1); }
else if (url.startsWith("repos/ana/other/")) {
  const { run, job } = JSON.parse(readFileSync(dir + "/elsewhere", "utf8")); // minutes since each was made
  const ago = (minutes) => new Date(Date.now() - minutes * 60_000).toISOString();
  if (url.includes("/runs/4/jobs?")) { console.error("gh: Not Found (HTTP 404)"); process.exit(1); } // deleted since it was listed
  if (url.includes("/jobs?")) say({ jobs: [{ id: 1, name: "a", status: "queued", conclusion: null, created_at: ago(job) }] });
  else say({ workflow_runs: [4, 5].map((id) => ({ id, created_at: ago(run) })) });
}
else if (url.endsWith("/dispatches")) {
  const ref = args.find((a) => a.startsWith("ref=")).slice(4);
  const sha = git("rev-parse", "refs/heads/" + ref);
  if (!sha) { console.error("gh: No ref found (HTTP 422)"); process.exit(1); }
  const [red, long] = ["BAD", "LONG"].map((word) => git("grep", "-l", word, sha) !== undefined);
  const input = (name) => args.find((a) => a.startsWith("inputs[" + name + "]="))?.slice(name.length + 9);
  runs.unshift({ release: url.includes("release.yml"), command: input("run"), keep: input("keep"), id: 100 + runs.length, head_branch: ref, head_sha: sha, status: "in_progress", conclusion: null, html_url: "https://ci/" + runs.length, red, long, polls: 0 });
  save();
} else if (url.includes("/runs?")) say({ workflow_runs: runs.filter((r) => !r.release === !url.includes("release.yml")) });
else if (url.endsWith("/cancel")) { runs.find((r) => url.includes("/" + r.id + "/")).status = "completed"; save(); }
else if (url.includes("/jobs?")) {
  const r = runs.find((r) => url.includes("/" + r.id + "/"));
  const job = (id, name, conclusion, status = conclusion ? "completed" : "in_progress") => ({ id, name, status, conclusion, created_at: "2026-01-01T00:00:00Z", html_url: "https://ci/job/" + id });
  const scope = job(0, "scope", "success", "in_progress"); // as GitHub has said it of a job that was over
  let all;
  if (r.queued) all = [scope, job(1, "a", null, "queued")];
  else if (r.starting) all = [job(0, "scope", null)];
  else if (r.takes) all = [scope, ...Array.from({ length: r.takes }, (_, i) => job(i + 1, "a" + i, null))];
  else {
    const end = ++r.polls > 2 ? (r.red || r.long ? "failure" : "success") : null; // one that bin/try started
    if (end) Object.assign(r, { status: "completed", conclusion: end });
    save();
    if (r.command?.includes("dropped")) all = [job(0, "scope", "skipped")]; // the run was ended before it had a machine
    else all = r.command ? [job(0, "scope", "skipped"), job(1, "run", end && r.command.includes("in part") ? "failure" : end)] : [scope, job(1, "docs", "success"), job(2, "rust-ir", end && r.long ? "cancelled" : end), job(3, "check", end)];
  }
  say({ jobs: all });
} else if (url.endsWith("/logs")) {
  const [seen, line] = [dir + "/log-seen", (text) => console.log("2026-01-01T00:00:00Z " + text)];
  line("##[endgroup]");
  line("never green here");
  if (existsSync(seen)) for (const text of ["it is BAD", "##[error]exit 1", "Cleaning up orphan processes"]) line(text);
  writeFileSync(seen, "");
} else if (/[/]runs[/][0-9]+$/.test(url)) say(runs.find((r) => url.endsWith("/" + r.id)));
else { console.error("gh: what is " + args.join(" ")); process.exit(1); }
`;

let dir = "";
let n = 0;
const work = () => join(dir, "work");
const git = (...args: string[]): string =>
  Bun.spawnSync(["git", ...args], { cwd: work() })
    .stdout.toString()
    .trim();
const branches = (): string[] =>
  Bun.spawnSync(["git", `--git-dir=${dir}/origin`, "for-each-ref", "--format=%(refname:short)"])
    .stdout.toString()
    .trim()
    .split("\n");
const asked = (): string => (existsSync(join(dir, "asked")) ? readFileSync(join(dir, "asked"), "utf8") : "");
const write = (file: string, text: string): void => writeFileSync(join(work(), file), text);
const others = (...runs: object[]): void => {
  writeFileSync(join(dir, "others"), JSON.stringify(runs));
  renameSync(join(dir, "others"), join(dir, "runs.json"));
};

const start = (...args: string[]) => startWith({}, ...args);
function startWith(more: Record<string, string>, ...args: string[]) {
  const child = Bun.spawn([process.execPath, join(ROOT, "scripts/try/run.ts"), "--repo", work(), ...args], {
    env: { ...process.env, ...more, FAKE: dir, PATH: `${dir}/bin:${process.env.PATH}`, GH_POLL_MS: "50" },
    stdout: "pipe",
    stderr: "pipe",
  });
  const answer = Promise.all([child.exited, new Response(child.stdout).text(), new Response(child.stderr).text()]);
  return { child, done: answer.then(([code, out, err]) => ({ code, out: out + err })) };
}

async function until(what: () => boolean): Promise<void> {
  for (const end = Date.now() + 30_000; !what(); await Bun.sleep(20)) if (Date.now() > end) throw new Error(`never: ${what}`);
}

beforeEach(() => {
  dir = join(all, String(n++));
  mkdirSync(join(dir, "bin"), { recursive: true });
  mkdirSync(work());
  writeFileSync(join(dir, "bin/gh"), GH);
  chmodSync(join(dir, "bin/gh"), 0o755);
  git("init", "-q", "--bare", join(dir, "origin"));
  git("init", "-q", "-b", "feat");
  git("config", "user.name", "a");
  git("config", "user.email", "a@example.com");
  git("remote", "add", "origin", "https://github.com/ana/toy.git");
  git("config", `url.${join(dir, "origin")}.insteadOf`, "https://github.com/ana/toy.git");
  write(".gitignore", "tmp\n");
  write("a.txt", "1\n");
  git("add", "-A");
  git("commit", "-qm", "start");
  git("push", "-q", "origin", "feat");
});

describe("a try", () => {
  it("is what the files are now, on what is published, and leaves nothing behind", async () => {
    write("a.txt", "2\n");
    git("commit", "-qam", "not published");
    write("new.txt", "3\n");
    write("tmp", "ignored\n");
    const [head, status] = [git("rev-parse", "HEAD"), git("status", "--porcelain")];
    // Neither who works here nor when, also where the environment says it, which goes before the settings of git.
    const mine = { GIT_AUTHOR_EMAIL: "a@example.com", GIT_COMMITTER_EMAIL: "a@example.com", GIT_COMMITTER_DATE: "@0 +0000" };
    const { code, out } = await startWith(mine, "rust-ir", "docs", "--name", "ana").done;
    expect(out).toContain("green: 4 jobs");
    expect(code).toBe(0);
    expect(branches()).toEqual(["feat"]);
    expect([git("rev-parse", "HEAD"), git("status", "--porcelain")]).toEqual([head, status]);
    const { head_sha: sha } = JSON.parse(readFileSync(join(dir, "runs.json"), "utf8"))[0];
    expect(git("rev-parse", `${sha}^`)).toBe(git("rev-parse", "origin/feat"));
    expect(git("log", "-1", "--format=%an %ae %cn %ce", sha)).toBe("try try@localhost try try@localhost");
    expect(Date.now() / 1000 - Number(git("log", "-1", "--format=%ct", sha))).toBeLessThan(60);
    expect(git("ls-tree", "--name-only", sha).split("\n")).toEqual([".gitignore", "a.txt", "new.txt"]);
    expect(asked()).toContain("ref=try/ana -f inputs[scratch]=false -f inputs[legs]=rust-ir docs -f inputs[verdicts]=refs/pull/7/merge");
  }, 30_000);

  /** Publishes that commit as the branch, made so many hours ago. */
  const leave = (commit: string, ref: string, hoursAgo: number, cwd = work()): void => {
    const at = Math.floor(Date.now() / 1000) - hoursAgo * 3600;
    const text = Bun.spawnSync(["git", "cat-file", "commit", commit], { cwd }).stdout.toString();
    const older = Buffer.from(text.replace(/> \d+ [+-]\d+$/gm, `> ${at} +0000`));
    const made = Bun.spawnSync(["git", "hash-object", "-t", "commit", "-w", "--stdin"], { cwd, stdin: older }).stdout.toString().trim();
    Bun.spawnSync(["git", "push", "-q", "origin", `${made}:refs/heads/${ref}`], { cwd });
  };

  it("takes away what an earlier one has left behind for a day, and nothing that is younger, not its own or not under try/", async () => {
    const left = (ref: string, hoursAgo: number, cwd = work()): void => {
      const commit = new Git(cwd).onto("origin/feat", "origin/feat^{tree}", `refs/heads/${ref}`);
      leave(commit, ref, hoursAgo, cwd);
    };
    left("try/old", 25);
    left("try/young", 23);
    left("old", 999);
    const another = join(dir, "another");
    Bun.spawnSync(["git", "clone", "-q", join(dir, "origin"), another]);
    left("try/elsewhere", 99, another);
    // Work of somebody's own under that name, and a branch that begins where a try of another name stood.
    git("commit", "-q", "--allow-empty", "-m", "try/mine: not landed, deleted when its run ends");
    leave("HEAD", "try/mine", 99);
    leave(new Git(work()).onto("origin/feat", "origin/feat^{tree}", "refs/heads/try/ana"), "try/from-ana", 99);
    git("reset", "-q", "--hard", "origin/feat");
    expect(branches()).toEqual(["feat", "old", "try/elsewhere", "try/from-ana", "try/mine", "try/old", "try/young"]);
    const { code, out } = await start("docs").done;
    expect([code, out.match(/^.*left behind.*$/gm)]).toEqual([0, ["try/old was left behind more than a day ago, and is deleted now"]]);
    expect(branches()).toEqual(["feat", "old", "try/elsewhere", "try/from-ana", "try/mine", "try/young"]);
  }, 60_000);

  it("waits for its answer though nobody can say what earlier ones have left behind", async () => {
    const real = Bun.which("git");
    const broken = `case "$*" in "ls-remote origin refs/heads/try/"*) echo "fatal: unable to access" >&2; exit 128;; esac`;
    writeFileSync(join(dir, "bin/git"), `#!/bin/sh\n${broken}\nexec ${real} "$@"\n`, { mode: 0o755 });
    write("a.txt", "BAD\n");
    const { code, out } = await start("rust-ir").done;
    expect(out).toContain("what earlier ones have left behind stays for now: git ls-remote: fatal: unable to access");
    expect([code, out.includes("it is BAD"), branches()]).toEqual([1, true, ["feat"]]);
  }, 30_000);

  it("that is red shows each red job with the end of its log", async () => {
    write("a.txt", "BAD\n");
    const { code, out } = await start().done;
    expect(code).toBe(1);
    expect(out).toContain("✗ rust-ir   here: bin/check rust-ir   https://ci/job/2\n  never green here\n  it is BAD\n");
    expect(out).toContain("failure: rust-ir ");
    expect(branches()).toEqual(["feat"]);
  }, 30_000);

  it("names a job that ran out of its time, which GitHub calls cancelled", async () => {
    write("a.txt", "LONG\n");
    const { code, out } = await start().done;
    expect(code).toBe(1);
    expect(out).toContain("failure: rust-ir (ended before it had an answer) ");
  }, 30_000);

  it("of a release starts that workflow, which has no legs", async () => {
    const { code, out } = await start("--release", "--name", "ana").done;
    expect([code, out.includes("green: 4 jobs"), branches()]).toEqual([0, true, ["feat"]]);
    expect(asked()).toContain("workflows/release.yml/dispatches -f ref=try/ana\n");
    expect((await start("--release", "docs").done).code).toBe(2);
  }, 30_000);

  it("of one command says what that said, brings back what it was to keep, and ends as it did", async () => {
    const kept = join(ROOT, "tmp/kept/try-test-ana");
    const run = (command: string, ...args: string[]) => start("--run", command, "--name", "try-test-ana", ...args).done;
    const { code, out } = await run("echo a; exit 7", "--on", "macos", "--minutes", "5", "--keep", "x.log");
    expect([code, out]).toEqual([7, expect.stringContaining("\necho a; exit 7\n")]);
    expect(readFileSync(join(kept, "x.log"), "utf8")).toBe("kept");
    rmSync(kept, { recursive: true });
    expect(asked()).toContain("-f inputs[run]=echo a; exit 7 -f inputs[on]=macos-15 -f inputs[minutes]=5 -f inputs[keep]=x.log\n");
    expect((await run("true")).code).toBe(0);
    expect(await run("sleep 9999")).toEqual({ code: 124, out: expect.stringContaining("ended after 30 minutes") });
    expect(await run("never")).toEqual({ code: 1, out: expect.stringContaining("which has not run") });
    expect(await run("dropped")).toEqual({ code: 1, out: expect.stringContaining("the run has ended before it came to the command") });
    const inPart = await run("kept in part", "--keep", "x.log");
    expect(inPart).toEqual({ code: 1, out: expect.stringContaining("what it was to leave did not come whole") });
    rmSync(kept, { recursive: true });
    const before = asked();
    for (const wrong of [
      ["a", "docs"],
      ["a", "--on", "beos"],
      ["a", "--on", "constructor"],
      ["a", "--minutes", "0"],
      ["a", "--release"],
      [" "],
    ])
      expect((await run(...(wrong as [string]))).code).toBe(2);
    const home = ["", "home", "ana", "x"].join("/");
    expect([await run(`ls ${home}`), asked()]).toEqual([{ code: 1, out: expect.stringContaining("nothing was pushed") }, before]);
    expect(branches()).toEqual(["feat"]);
  }, 60_000);

  it("goes on when a request is lost, and ends at once when the question is wrong", async () => {
    writeFileSync(join(dir, "lost"), "");
    expect((await start("--name", "ana").done).code).toBe(0);
    git("config", "remote.origin.url", join(dir, "origin")); // no GitHub, so gh cannot know the repository
    const before = asked().split("\n").length;
    const { code, out } = await start("--name", "ana").done;
    expect([code, out.includes("failed to run git"), asked().split("\n").length]).toEqual([1, true, before + 1]);
    expect(branches()).toEqual(["feat"]);
  }, 30_000);

  it("goes on when GitHub does not find the run yet that it has just begun", async () => {
    writeFileSync(join(dir, "young"), "");
    expect((await start("--name", "ana").done).code).toBe(0);
    expect(existsSync(join(dir, "young"))).toBe(false);
  });

  it("asks one question a round while it runs", async () => {
    expect((await start("--name", "ana").done).code).toBe(0);
    const [, since = ""] = asked().split("/dispatches");
    const questions = since.split("\n").flatMap((line) => /\/(runs\?|runs\/100$|jobs\?)/.exec(line)?.[1] ?? []);
    expect(questions).toEqual(["runs?", "jobs?", "jobs?", "jobs?", "runs/100"]);
  }, 30_000);

  it("waits for the next hour's questions where this hour's are used up, and says so", async () => {
    writeFileSync(join(dir, "spent"), "");
    const { code, out } = await start("--name", "ana").done;
    expect([code, Date.now() >= 1000 * Number(readFileSync(join(dir, "reset"), "utf8"))]).toEqual([0, true]);
    expect(out.split("limit of questions for this login is used up until ").length).toBe(2);
    expect(asked().split("/runs?")[0]).toBe("api repos/{owner}/{repo}/actions/workflows/ci.yml");
    expect(asked().split("api repos/{owner}/{repo}\n").length).toBe(2);
  }, 30_000);

  it("that is interrupted takes its branch away also where GitHub does not answer", async () => {
    write("a.txt", "2\n");
    const { child, done } = start("--name", "ana");
    await until(() => branches().includes("try/ana") && asked().includes("/jobs?"));
    writeFileSync(join(dir, "spent"), "for good");
    child.kill("SIGINT");
    const { code, out } = await done;
    expect([code, branches()]).toEqual([130, ["feat"]]);
    expect(out).toContain("the run goes on, https://ci/0: repos/{owner}/{repo}/actions/runs/100/cancel: API rate limit exceeded");
  }, 30_000);

  it("that is ended while it asks for its turn does not ask to the end", async () => {
    writeFileSync(join(dir, "slow"), "10000");
    const { child, done } = start("--name", "ana");
    await until(() => asked().includes("/runs?"));
    const since = Date.now();
    child.kill("SIGTERM");
    expect([(await done).code, Date.now() - since < 8000, branches()]).toEqual([130, true, ["feat"]]);
  }, 30_000);

  it("with anything private or secret in it is not pushed", async () => {
    write("key.txt", `token = ghp_${"a".repeat(36)}\n`);
    write(".env", "A=1\n");
    const { code, out } = await start().done;
    expect([code, out.includes("key.txt:1: a key or a token"), out.includes(".env: a file that holds secrets")]).toEqual([1, true, true]);
    expect(out).not.toContain("ghp_");
    expect([asked(), branches()]).toEqual(["", ["feat"]]);
  }, 30_000);

  const run = (id: number, head_branch: string, more = {}) => ({
    id,
    head_branch,
    head_sha: "0",
    status: "in_progress",
    conclusion: null,
    ...more,
  });

  it("waits while other tries have the machines, or while jobs of a pull request wait for one", async () => {
    others(run(1, "try/x", { takes: 12 }), run(2, "try/y", { starting: true }));
    const { done } = start("docs", "rust-ir", "--name", "ana");
    const gone = run(2, "try/y", { status: "completed", starting: true });
    const more = async () => {
      const before = asked().split("/runs?").length;
      await until(() => asked().split("/runs?").length > before + 2);
      expect(branches()).toEqual(["feat"]);
    };
    await more();
    others(run(1, "try/x", { takes: 5 }), gone, run(3, "feat", { queued: true }));
    await more();
    others(run(1, "try/x", { takes: 5 }), gone, run(3, "feat", { takes: 5 }));
    const { code, out } = await done;
    expect(code).toBe(0);
    expect(out).toContain("waiting: try/x, try/y have the machines\nwaiting: jobs of feat wait for a machine\n");
  }, 60_000);

  it("gives way to a landing without machines, and not to a try whose jobs are held back", async () => {
    others(run(1, "try/queue", { queued: true }), run(2, "try/x", { queued: true }));
    const { done } = start("docs", "--name", "ana");
    await until(() => asked().split("/runs?").length > 4);
    expect(branches()).toEqual(["feat"]);
    others(run(1, "try/queue", { takes: 5 }), run(2, "try/x", { queued: true }));
    const { code, out } = await done;
    expect([code, out.split("waiting: ").length]).toEqual([0, 2]);
    expect(out).toContain("waiting: a landing goes first, and jobs of try/queue wait for a machine\n");
  }, 60_000);

  it("gives way to landings and to pull requests for a while and not for ever, and ends nobody's run", async () => {
    for (const [branch, its, says, to] of [
      ["try/queue-2", { queued: true }, "a landing goes first, and jobs of try/queue-2 wait for a machine", "landings"],
      ["try/queue-2", { takes: 30 }, "a landing goes first: try/queue-2 has the machines", "landings"],
      ["feat", { queued: true }, "jobs of feat wait for a machine", "pull requests"],
    ] as const) {
      others(run(1, branch, its));
      const { code, out } = await start("docs", "--name", "ana").done;
      expect([code, out]).toEqual([0, expect.stringContaining(`waiting: ${says}\nno longer waiting for ${to}, after `)]);
    }
    expect(asked()).not.toContain("/cancel");
  }, 60_000);

  it("is found by --status, with what is red and who waits for a turn", async () => {
    others(
      run(3, "try/x", { takes: 2, html_url: "https://ci/3" }),
      run(2, "feat", { takes: 9 }),
      run(1, "try/y", { status: "completed", conclusion: "failure", html_url: "https://ci/1" }),
    );
    expect((await start("--status").done).out).toMatch(
      /^try\/x: \d+ min, 1 of 3 jobs {3}https:\/\/ci\/3\ntry\/y: failure {3}https:\/\/ci\/1\n$/,
    );
    others(run(3, "try/x", { starting: true }), run(2, "try/z", { starting: true }));
    const waits = start("--name", "ana");
    await until(() => existsSync(join(work(), ".git/try.lock")));
    const line = process.platform === "linux" ? "ana: next, once there are machines" : "";
    expect((await start("--status").done).out).toContain(line);
    waits.child.kill("SIGTERM");
    expect((await waits.done).code).toBe(130);
  }, 30_000);

  it("of a few legs starts beside a whole gate, and a second whole gate does not", async () => {
    others(run(1, "try/x", { starting: true }), run(2, "try/y", { takes: 3 }));
    expect((await start("docs", "rust-ir", "--name", "ana").done).out).not.toContain("waiting");
    const whole = start("--name", "bo");
    await until(() => asked().split("/runs?").length > 4);
    expect(asked().split("orgs/").length).toBe(2); // the first try's: one that waits anyway does not ask what else is in its way
    others(run(1, "try/x", { status: "completed", starting: true }), run(2, "try/y", { takes: 3 }));
    expect((await whole.done).out).toContain("waiting: try/x, try/y have the machines");
  }, 60_000);

  it("that is interrupted ends its run and takes its branch away, unless another try has it by then", async () => {
    write("a.txt", "2\n");
    const first = start("--name", "ana");
    await until(() => branches().includes("try/ana") && asked().includes("/jobs?"));
    first.child.kill("SIGINT");
    expect((await first.done).code).toBe(130);
    expect(asked()).toContain("/cancel");
    expect(branches()).toEqual(["feat"]);

    const second = start("--name", "ana");
    await until(() => branches().includes("try/ana") && asked().split("/dispatches").length > 2);
    git("push", "-q", "--force", "origin", "feat:refs/heads/try/ana");
    expect((await second.done).out).toContain("try/ana is another try's now");
    expect(branches()).toEqual(["feat", "try/ana"]);
  }, 60_000);

  /** Minutes since the run of the other repository was made, and since its job was. */
  const elsewhere = (run: number, job: number) => {
    writeFileSync(join(dir, "next"), JSON.stringify({ run, job }));
    renameSync(join(dir, "next"), join(dir, "elsewhere"));
  };

  it("gives way to a pull request of another repository for a while, as far as it can see", async () => {
    elsewhere(9, 5);
    const { done } = start("--name", "ana");
    await until(() => asked().split("orgs/").length > 3);
    expect(branches()).toEqual(["feat"]);
    elsewhere(9, 0); // this job has only just come
    const { code, out } = await done;
    expect([code, out.includes("waiting: pull requests of other repositories wait for a machine\n")]).toEqual([0, true]);
    expect(asked()).not.toContain("ana/asleep");
    elsewhere(9, 5);
    expect((await start("--name", "ana").done).out).toContain("\nno longer waiting for pull requests, after ");
    elsewhere(60 * 24 * 90, 60 * 24 * 90); // forgotten by GitHub
    expect((await start("--name", "ana").done).out).not.toContain("waiting");
  }, 60_000);

  it("takes as many machines as its legs have jobs, about", () => {
    expect([machinesFor(["docs", "rust-ir"]), machinesFor(["corpus-ts", "corpus-rust", "docs"])]).toEqual([6, 15]);
    expect(machinesFor(["corpus-ts.3of12"])).toBe(3);
    expect(machinesFor([])).toBe(machinesFor(Array.from({ length: 30 }, () => "docs")));
  });

  it("has a commit of its own, also beside another of the same files in the same second", () => {
    const [here, head] = [new Git(work()), git("rev-parse", "HEAD")];
    const all = Array.from({ length: 5 }, () => here.onto(head, `${head}^{tree}`, tryRef("ana")));
    expect(new Set(all).size).toBe(5);
    expect(new Set(all.map((sha) => git("rev-parse", `${sha}^{tree}`))).size).toBe(1);
  });

  it("keeps what an earlier one brought back until all of the new is there", () => {
    const [from, to] = [join(dir, "from"), join(dir, "kept/ana")];
    for (const of of [from, to]) mkdirSync(of, { recursive: true });
    writeFileSync(join(to, "old.log"), "old");
    expect(() => replace(join(dir, "is not there"), to)).toThrow();
    writeFileSync(join(from, "a.log"), "1");
    const [kept, beside] = [() => readdirSync(to), () => readdirSync(join(dir, "kept"))];
    expect([kept(), beside()]).toEqual([["old.log"], ["ana"]]);
    replace(from, to);
    expect([kept(), beside()]).toEqual([["a.log"], ["ana"]]);
    rmSync(join(dir, "kept"), { recursive: true });
    replace(from, to);
    expect(kept()).toEqual(["a.log"]);
  });

  it("can name no branch but one under try/", () => {
    expect(tryRef("ana-2")).toBe("refs/heads/try/ana-2");
    for (const name of ["", "../main", "a/b", "-x", "a..b", "a b", "a:main", "+a", "x.lock"]) expect(() => tryRef(name)).toThrow("--name");
  });
});

describe("what must not be published", () => {
  const found = (file: string, text: string) => privateIn(file, new TextEncoder().encode(text)).length;
  it("is a path of a machine, an address, a key, and a file that holds them by its name", () => {
    const home = ["", "home", "ana", "x"].join("/");
    expect([found("a.md", home), found("a.ts", ["ana", "mail.net"].join("@")), found("a.bin", `-----BEGIN ${"PRIVATE"} KEY-----`)]).toEqual(
      [1, 1, 1],
    );
    for (const file of [".env", "x/.env.local", "id_rsa", "a/server.pem", "credentials.json"])
      expect(`${file} ${found(file, "")}`).toBe(`${file} 1`);
    for (const file of [".env.example", "a.md", "keys.ts"]) expect(`${file} ${found(file, "me@example.com")}`).toBe(`${file} 0`);
    expect(found("a.md", ["ana", "mail.example"].join("@"))).toBe(0);
  });

  it("is not the test data of a standard, as long as it is what the standard published", () => {
    const file = "src/crates/ir/vectors/urltestdata.json";
    const data = readFileSync(join(ROOT, file));
    expect(privateIn(file, data)).toEqual([]);
    expect(privateIn(file, Buffer.concat([data, Buffer.from("\n")])).length).toBeGreaterThan(0);
    expect(privateIn("other.json", data).length).toBeGreaterThan(0);
  });
});
