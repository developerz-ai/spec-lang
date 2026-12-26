// The GitHub side of bin/pr, through the `gh` command line and its login.
import { ROOT } from "../lib/files.ts";
import { type Check, type Pull, type Review, severity, type Thread } from "./state.ts";

/** How often GitHub is asked while something is waited for, one question each time; the tests have no time to lose. */
export const POLL_MS = Number(process.env.GH_POLL_MS ?? 30_000);

/** So long one question may take: with no way to GitHub `gh` waits for ever. */
const ANSWER_MS = 60_000;

// Without `env` Bun gives a child the environment it was started with, not what this process has set since: GH_REPO.
const how = () => ({ cwd: ROOT, env: process.env, stdin: "ignore", stdout: "pipe", stderr: "pipe", timeout: ANSWER_MS }) as const;

/** GitHub gave no answer, or none that helps: what was asked for, and what it said. */
export class NoAnswer extends Error {
  /** It knows no such thing, or not yet: not all of its machines hear of a new one at once. */
  get isMissing(): boolean {
    return /HTTP 404/.test(this.message);
  }
}

/** What a question is about: the path of `gh api`, and of another command its first two words. */
const subject = (args: string[]): string =>
  (args[0] === "api" && args.find((a) => /^(repos|orgs)\//.test(a))) || `gh ${args.slice(0, 2).join(" ")}`;
const wrong = (args: string[], isLate: boolean, err: string): NoAnswer =>
  new NoAnswer(`${subject(args)}: ${isLate ? `timed out after ${ANSWER_MS / 1000} s` : err.trim().replace(/^gh: /, "")}`);

export function gh(...args: string[]): string {
  const r = Bun.spawnSync(["gh", ...args], how());
  if (r.exitCode !== 0) throw wrong(args, r.exitedDueToTimeout === true, r.stderr.toString());
  return r.stdout.toString();
}

/** The same, and meanwhile this process hears a signal: whoever waits asks one question after the other. */
async function run(args: string[]): Promise<{ out: string; err: string; code: number; isLate: boolean }> {
  const child = Bun.spawn(["gh", ...args], how());
  const [out, err, code] = await Promise.all([new Response(child.stdout).text(), new Response(child.stderr).text(), child.exited]);
  return { out, err, code, isLate: child.signalCode !== null };
}

async function answered(args: string[]): Promise<string> {
  const { out, err, code, isLate } = await run(args);
  if (code !== 0) throw wrong(args, isLate, err);
  return out;
}

/** This hour's questions are used up. `until`: when there are new ones, where GitHub says so. */
export class Spent extends Error {
  constructor(readonly until?: number) {
    super(
      `GitHub's limit of questions for this login is used up${until === undefined ? "" : ` until ${new Date(until).toTimeString().slice(0, 8)}`}`,
    );
  }
}

/** What is done until there are new questions; the queue, which can do without GitHub, does otherwise. */
export const patience = {
  wait: async (spent: Spent): Promise<void> => {
    const until = spent.until ?? Date.now() + 2 * POLL_MS;
    console.error(`${new Spent(until).message}: waiting`);
    await Bun.sleep(until - Date.now());
  },
};

/**
 * Asks GitHub. The questions of an hour are counted for everybody who has this login. Where they are used up, that is no
 * answer: it says so, and asks again when there are new ones.
 */
export async function ask(...args: string[]): Promise<string> {
  for (;;) {
    try {
      return await answered(args);
    } catch (e) {
      const { message } = e as Error;
      if (!/rate limit/i.test(message)) throw e;
      // Too many at once is another limit, which has no end to ask for.
      await patience.wait(new Spent(/secondary/i.test(message) ? undefined : await renewed(args)));
    }
  }
}

/**
 * When the limit that a question counts against begins anew. A refusal says so in its headers; `gh api rate_limit` has
 * been seen to name thousands of questions that were left while each was refused.
 */
async function renewed(args: string[]): Promise<number | undefined> {
  // `gh pr` and `gh repo` ask by GraphQL, which is counted apart.
  const isRest = args[0] === "run" || (args[0] === "api" && args[1] !== "graphql");
  const { out } = await run(["api", "-i", ...(isRest ? ["repos/{owner}/{repo}"] : ["graphql", "-f", "query={viewer{login}}"])]);
  const says = (header: string) => new RegExp(`^x-ratelimit-${header}: (\\d+)`, "im").exec(out)?.[1];
  // Some seconds later: at that very moment it has been seen to refuse still.
  return says("remaining") === "0" ? Math.max(Number(says("reset")) * 1000 + POLL_MS / 6, Date.now() + 2 * POLL_MS) : undefined;
}

/** What a runner says last of every job. */
const WHOLE = "Cleaning up orphan processes";

/** The job's own log. For some seconds after a job has ended GitHub has none of it, or only the beginning. */
export async function jobLog(job: number | string, wait = 3000): Promise<string> {
  for (let left = 10; ; left--) {
    const log = await ask("api", "--allow-escape-sequences", `repos/{owner}/{repo}/actions/jobs/${job}/logs`).catch((e) => {
      if (left === 0 || !(e instanceof NoAnswer && e.isMissing)) throw e;
      return "";
    });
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
        : c.conclusion === "SKIPPED" || c.conclusion === "NEUTRAL" || c.conclusion === "CANCELLED" // the run was ended: `check` is red
          ? "skipped"
          : "fail";
  return { name: c.name, state, url: c.detailsUrl };
}

/** A pull request by its number, as every question about it names it. */
export type Named = { owner: string; name: string; number: string };

/** The pull request of this number, or the current branch's. */
export async function named(number?: string): Promise<Named> {
  const repo = await ask("repo", "view", "--json", "nameWithOwner", "--jq", ".nameWithOwner");
  const [owner, name] = repo.trim().split("/") as [string, string];
  return { owner, name, number: number ?? (await ask("pr", "view", "--json", "number", "--jq", ".number")).trim() };
}

/** How it stands now: one question, unless it has more than 100 threads. */
export async function pull({ owner, name, number }: Named): Promise<Pull> {
  const threads: Thread[] = [];
  let cursor: string | undefined;
  for (;;) {
    const page = cursor === undefined ? [] : ["-f", `threads=${cursor}`];
    const { data } = JSON.parse(
      await ask("api", "graphql", "-f", `query=${QUERY}`, "-f", `owner=${owner}`, "-f", `name=${name}`, "-F", `number=${number}`, ...page),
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
