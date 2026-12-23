// bin/pr against a `gh` that answers as GitHub does: the gate of the pull request ends when it has been asked about three times.
import { afterAll, beforeEach, describe, expect, it } from "bun:test";
import { chmodSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { ROOT } from "../lib/files.ts";

const GH = `#!/usr/bin/env bun
import { appendFileSync, existsSync, readFileSync, rmSync, writeFileSync } from "node:fs";
const [dir, args] = [process.env.FAKE, process.argv.slice(2)];
const about = args[0] === "api" ? args.slice(1, 3).filter((a) => a !== "-f").join(" ") : args[0];
const file = (name) => (existsSync(dir + "/" + name) ? readFileSync(dir + "/" + name, "utf8") : "");
appendFileSync(dir + "/asked", about + "\\n");
if (existsSync(dir + "/spent")) { // until somebody has asked when there are new questions: in a second or two
  if (about === "-i graphql") {
    writeFileSync(dir + "/reset", String(Math.ceil(Date.now() / 1000) + 1));
    console.log("HTTP/2.0 403 Forbidden\\r\\nX-Ratelimit-Remaining: 0\\r\\nX-Ratelimit-Reset: " + file("reset") + "\\r\\n");
    rmSync(dir + "/spent");
  }
  console.error("gh: API rate limit exceeded for user ID 1.");
  process.exit(1);
} else if (about === "repo") console.log("ana/toy");
else if (about === "pr") console.log("7");
else if (about === "graphql") {
  const head = "a".repeat(40);
  const ended = file("asked").split("\\ngraphql").length > 3;
  const gate = { __typename: "CheckRun", name: "check", status: ended ? "COMPLETED" : "IN_PROGRESS", conclusion: ended ? "SUCCESS" : null, detailsUrl: "" };
  const review = { author: { login: "developerz-ai" }, state: "COMMENTED", body: "<!-- dz-reviewed-head: " + head + " -->", commit: { oid: head } };
  const pullRequest = {
    number: 7, url: "https://pull/7", headRefOid: head, mergeable: "MERGEABLE", reviews: { nodes: [review] },
    reviewThreads: { pageInfo: { hasNextPage: false, endCursor: null }, nodes: [] },
    commits: { nodes: [{ commit: { statusCheckRollup: { contexts: { nodes: [gate] } } } }] },
  };
  console.log(JSON.stringify({ data: { viewer: { login: "ana" }, repository: { pullRequest } } }));
} else { console.error("gh: what is " + args.join(" ")); process.exit(1); }
`;

const dir = mkdtempSync(join(tmpdir(), "pr-test-"));
afterAll(() => rmSync(dir, { recursive: true, force: true }));
beforeEach(() => {
  for (const name of ["asked", "spent"]) rmSync(join(dir, name), { force: true });
  writeFileSync(join(dir, "gh"), GH);
  chmodSync(join(dir, "gh"), 0o755);
});

async function wait(): Promise<{ code: number; out: string; asked: string[] }> {
  const child = Bun.spawn([process.execPath, join(ROOT, "scripts/pr/run.ts"), "wait"], {
    env: { ...process.env, FAKE: dir, PATH: `${dir}:${process.env.PATH}`, GH_POLL_MS: "50", TZ: "UTC" },
    stdout: "pipe",
    stderr: "pipe",
  });
  const [code, out, err] = await Promise.all([child.exited, new Response(child.stdout).text(), new Response(child.stderr).text()]);
  const asked = existsSync(join(dir, "asked")) ? readFileSync(join(dir, "asked"), "utf8").trim().split("\n") : [];
  return { code, out: out + err, asked };
}

describe("bin/pr wait", () => {
  it("asks which pull request it is once, and then one question a round", async () => {
    const { code, out, asked } = await wait();
    expect(asked).toEqual(["repo", "pr", "graphql", "graphql", "graphql"]);
    expect([code, out]).toEqual([0, "#7 https://pull/7\n  green, reviewed (commented), nothing open\n"]);
  }, 30_000);

  it("waits for the next hour's questions where this hour's are used up: that is no red check", async () => {
    writeFileSync(join(dir, "spent"), "");
    const { code, out, asked } = await wait();
    const reset = 1000 * Number(readFileSync(join(dir, "reset"), "utf8"));
    expect([code, Date.now() >= reset]).toEqual([0, true]);
    expect(out).toContain(`used up: waiting until ${new Date(reset).toISOString().slice(11, 19)}\n`);
    expect(asked).toEqual(["repo", "-i graphql", "repo", "pr", "graphql", "graphql", "graphql"]);
  }, 30_000);
});
