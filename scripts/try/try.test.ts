// bin/try against a repository in a folder and a `gh` that answers as GitHub does: a run is red when the work has BAD in it.
import { afterAll, beforeEach, describe, expect, it } from "bun:test";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { privateIn } from "../docs/private.ts";
import { ROOT } from "../lib/files.ts";
import { tryRef } from "./run.ts";

const all = mkdtempSync(join(tmpdir(), "try-test-"));
afterAll(() => rmSync(all, { recursive: true, force: true }));

const GH = `#!/usr/bin/env bun
import { appendFileSync, existsSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
const [dir, args] = [process.env.FAKE, process.argv.slice(2)];
const git = (...a) => { const r = Bun.spawnSync(["git", "--git-dir=" + dir + "/origin", ...a]); return r.exitCode === 0 ? r.stdout.toString().trim() : undefined; };
const file = dir + "/runs.json";
const runs = existsSync(file) ? JSON.parse(readFileSync(file, "utf8")) : [];
const save = () => { writeFileSync(file + process.pid, JSON.stringify(runs)); renameSync(file + process.pid, file); };
const url = args.find((a) => a.startsWith("repos/")) ?? "";
appendFileSync(dir + "/asked", args.join(" ") + "\\n");
if (process.env.GH_REPO !== "ana/toy") { console.error("unable to expand placeholder in path: failed to run git"); process.exit(1); }
const lost = dir + "/lost";
if (existsSync(lost)) { rmSync(lost); console.error("gh: Bad Gateway (HTTP 502)"); process.exit(1); }
if (args[0] === "pr") console.log("7");
else if (url.endsWith("/dispatches")) {
  const ref = args.find((a) => a.startsWith("ref=")).slice(4);
  const sha = git("rev-parse", "refs/heads/" + ref);
  if (!sha) { console.error("gh: No ref found (HTTP 422)"); process.exit(1); }
  const red = git("grep", "-l", "BAD", sha) !== undefined;
  runs.unshift({ id: 100 + runs.length, head_branch: ref, head_sha: sha, status: "in_progress", conclusion: null, html_url: "https://ci/" + runs.length, red, polls: 0 });
  save();
} else if (url.includes("/runs?")) {
  const own = runs.filter((r) => r.status !== "completed" && r.polls !== undefined);
  for (const r of own) if (++r.polls > 2) Object.assign(r, { status: "completed", conclusion: r.red ? "failure" : "success" });
  if (own.length > 0) save(); // the others are the test's to write
  console.log(JSON.stringify({ workflow_runs: runs }));
} else if (url.endsWith("/cancel")) { runs.find((r) => url.includes("/" + r.id + "/")).status = "completed"; save(); }
else if (url.includes("/jobs?")) {
  const r = runs.find((r) => url.includes("/" + r.id + "/"));
  const job = (id, name, status, conclusion) => ({ id, name, status, conclusion, created_at: "2026-01-01T00:00:00Z", html_url: "https://ci/job/" + id });
  const end = r.red ? "failure" : "success";
  console.log(JSON.stringify({ jobs: r.queued ? [job(1, "a", "queued", null)] : [job(1, "docs", "completed", "success"), job(2, "rust-ir", "completed", end), job(3, "check", "completed", end)] }));
} else if (url.endsWith("/logs")) console.log("2026-01-01T00:00:00Z ##[endgroup]\\n2026-01-01T00:00:00Z it is BAD\\n2026-01-01T00:00:00Z ##[error]exit 1");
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

function start(...args: string[]) {
  const child = Bun.spawn([process.execPath, join(ROOT, "scripts/try/run.ts"), "--repo", work(), ...args], {
    env: { ...process.env, FAKE: dir, PATH: `${dir}/bin:${process.env.PATH}`, TRY_POLL_MS: "50" },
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
    const { code, out } = await start("rust-ir", "docs", "--name", "ana").done;
    expect(out).toContain("green: 3 jobs");
    expect(code).toBe(0);
    expect(branches()).toEqual(["feat"]);
    expect([git("rev-parse", "HEAD"), git("status", "--porcelain")]).toEqual([head, status]);
    const { head_sha: sha } = JSON.parse(readFileSync(join(dir, "runs.json"), "utf8"))[0];
    expect(git("rev-parse", `${sha}^`)).toBe(git("rev-parse", "origin/feat"));
    expect(git("ls-tree", "--name-only", sha).split("\n")).toEqual([".gitignore", "a.txt", "new.txt"]);
    expect(asked()).toContain("ref=try/ana -f inputs[scratch]=false -f inputs[legs]=rust-ir docs -f inputs[verdicts]=refs/pull/7/merge");
  }, 30_000);

  it("that is red shows each red job with the end of its log", async () => {
    write("a.txt", "BAD\n");
    const { code, out } = await start().done;
    expect(code).toBe(1);
    expect(out).toContain("✗ rust-ir   here: bin/check rust-ir   https://ci/job/2\n  it is BAD\n");
    expect(out).toContain("failure: rust-ir ");
    expect(branches()).toEqual(["feat"]);
  }, 30_000);

  it("goes on when a request is lost, and ends at once when the question is wrong", async () => {
    writeFileSync(join(dir, "lost"), "");
    expect((await start("--name", "ana").done).code).toBe(0);
    git("config", "remote.origin.url", join(dir, "origin")); // no GitHub, so gh cannot know the repository
    const before = asked().split("\n").length;
    const { code, out } = await start("--name", "ana").done;
    expect([code, out.includes("failed to run git"), asked().split("\n").length]).toEqual([1, true, before + 1]);
    expect(branches()).toEqual(["feat"]);
  }, 30_000);

  it("with anything private or secret in it is not pushed", async () => {
    write("key.txt", `token = ghp_${"a".repeat(36)}\n`);
    write(".env", "A=1\n");
    const { code, out } = await start().done;
    expect([code, out.includes("key.txt:1: a key or a token"), out.includes(".env: a file that holds secrets")]).toEqual([1, true, true]);
    expect(out).not.toContain("ghp_");
    expect([asked(), branches()]).toEqual(["", ["feat"]]);
  }, 30_000);

  it("waits while two others run, or while jobs of a pull request wait for a machine", async () => {
    const run = (id: number, head_branch: string, more = {}) => ({
      id,
      head_branch,
      head_sha: "0",
      status: "in_progress",
      conclusion: null,
      ...more,
    });
    others(run(1, "try/x"), run(2, "try/y"));
    const { done } = start("--name", "ana");
    await until(() => asked().split("/runs?").length > 3);
    expect(branches()).toEqual(["feat"]);
    others(run(1, "try/x"), run(3, "feat", { queued: true }));
    const before = asked().split("/runs?").length;
    await until(() => asked().split("/runs?").length > before + 2);
    expect(branches()).toEqual(["feat"]);
    others(run(1, "try/x"), run(3, "feat", { status: "completed" }));
    const { code, out } = await done;
    expect(code).toBe(0);
    expect(out).toContain("waiting: try/x and try/y run\nwaiting: jobs of feat wait for a machine\n");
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
  });
});
