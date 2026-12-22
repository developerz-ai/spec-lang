// The GitHub side of bin/pr, through the `gh` command line and its login.
import { ROOT } from "../lib/files.ts";
import { type Check, type Pull, type Review, severity, type Thread } from "./state.ts";

export function gh(...args: string[]): string {
  // Without `env` Bun gives a child the environment it was started with, not what this process has set since: GH_REPO.
  const r = Bun.spawnSync(["gh", ...args], { cwd: ROOT, env: process.env, stdout: "pipe", stderr: "pipe" });
  if (r.exitCode !== 0) throw new Error(`gh ${args.slice(0, 2).join(" ")}: ${r.stderr.toString().trim()}`);
  return r.stdout.toString();
}

/** What a runner says last of every job. */
const WHOLE = "Cleaning up orphan processes";

/** The job's own log. For some seconds after a job has ended GitHub has only the beginning of it. */
export async function jobLog(job: number | string, wait = 3000): Promise<string> {
  for (let left = 10; ; left--) {
    const log = gh("api", "--allow-escape-sequences", `repos/{owner}/{repo}/actions/jobs/${job}/logs`);
    if (left === 0 || log.includes(WHOLE)) return log;
    await Bun.sleep(wait);
  }
}

const QUERY = `query($owner: String!, $name: String!, $number: Int!, $threads: String) {
  viewer { login }
  repository(owner: $owner, name: $name) { pullRequest(number: $number) {
    number url headRefOid mergeable
    reviews(last: 100) { nodes { author { login } state body commit { oid } } }
    reviewThreads(first: 100, after: $threads) {
      pageInfo { hasNextPage endCursor }
      nodes { id isResolved path line originalLine url: id
        first: comments(first: 1) { nodes { author { login } body url } }
        last: comments(last: 1) { nodes { author { login } } } }
    }
    commits(last: 1) { nodes { commit { statusCheckRollup { contexts(first: 100) { nodes {
      __typename
      ... on CheckRun { name status conclusion detailsUrl }
      ... on StatusContext { context state targetUrl }
    } } } } } }
  } }
}`;

type Context =
  | { __typename: "CheckRun"; name: string; status: string; conclusion: string | null; detailsUrl: string }
  | { __typename: "StatusContext"; context: string; state: string; targetUrl: string | null };
type Node = {
  id: string;
  isResolved: boolean;
  path: string;
  line: number | null;
  originalLine: number | null;
  first: { nodes: { author: { login: string } | null; body: string; url: string }[] };
  last: { nodes: { author: { login: string } | null }[] };
};
type Answer = {
  data: {
    viewer: { login: string };
    repository: {
      pullRequest: {
        number: number;
        url: string;
        headRefOid: string;
        mergeable: string;
        reviews: { nodes: { author: { login: string } | null; state: string; body: string; commit: { oid: string } | null }[] };
        reviewThreads: { pageInfo: { hasNextPage: boolean; endCursor: string }; nodes: Node[] };
        commits: { nodes: { commit: { statusCheckRollup: { contexts: { nodes: Context[] } } | null } }[] };
      };
    };
  };
};

function check(c: Context): Check {
  if (c.__typename === "StatusContext") {
    const state = c.state === "SUCCESS" ? "pass" : c.state === "PENDING" || c.state === "EXPECTED" ? "pending" : "fail";
    return { name: c.context, state, url: c.targetUrl ?? "" };
  }
  const state =
    c.status !== "COMPLETED"
      ? "pending"
      : c.conclusion === "SUCCESS"
        ? "pass"
        : c.conclusion === "SKIPPED" || c.conclusion === "NEUTRAL"
          ? "skipped"
          : "fail";
  return { name: c.name, state, url: c.detailsUrl };
}

/** The pull request named, or the current branch's. */
export function pull(number?: string): Pull {
  const [owner, name] = gh("repo", "view", "--json", "nameWithOwner", "--jq", ".nameWithOwner").trim().split("/") as [string, string];
  const n = number ?? gh("pr", "view", "--json", "number", "--jq", ".number").trim();
  const threads: Thread[] = [];
  let cursor: string | undefined;
  for (;;) {
    const page = cursor === undefined ? [] : ["-f", `threads=${cursor}`];
    const { data } = JSON.parse(
      gh("api", "graphql", "-f", `query=${QUERY}`, "-f", `owner=${owner}`, "-f", `name=${name}`, "-F", `number=${n}`, ...page),
    ) as Answer;
    const pr = data.repository.pullRequest;
    for (const t of pr.reviewThreads.nodes) {
      const opening = t.first.nodes[0];
      if (t.isResolved || opening === undefined) continue;
      threads.push({
        id: t.id,
        path: t.path,
        line: t.line ?? t.originalLine,
        severity: severity(opening.body),
        author: opening.author?.login ?? "ghost",
        body: opening.body,
        answered: t.last.nodes[0]?.author?.login === data.viewer.login && opening.author?.login !== data.viewer.login,
        url: opening.url,
      });
    }
    if (pr.reviewThreads.pageInfo.hasNextPage) {
      cursor = pr.reviewThreads.pageInfo.endCursor;
      continue;
    }
    const contexts = pr.commits.nodes[0]?.commit.statusCheckRollup?.contexts.nodes ?? [];
    const reviews: Review[] = pr.reviews.nodes.map((r) => ({
      author: r.author?.login ?? "ghost",
      state: r.state,
      head: r.commit?.oid ?? "",
      body: r.body,
    }));
    return { number: pr.number, url: pr.url, head: pr.headRefOid, mergeable: pr.mergeable, checks: contexts.map(check), threads, reviews };
  }
}

/** Answer a review thread, and close it when the answer settles it. */
export function reply(thread: string, body: string, resolve: boolean): void {
  gh(
    "api",
    "graphql",
    "-f",
    "query=mutation($id: ID!, $body: String!) { addPullRequestReviewThreadReply(input: {pullRequestReviewThreadId: $id, body: $body}) { comment { id } } }",
    "-f",
    `id=${thread}`,
    "-f",
    `body=${body}`,
  );
  if (!resolve) return;
  gh(
    "api",
    "graphql",
    "-f",
    "query=mutation($id: ID!) { resolveReviewThread(input: {threadId: $id}) { thread { id } } }",
    "-f",
    `id=${thread}`,
  );
}
