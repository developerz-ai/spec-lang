// What a pull request still needs, from what GitHub says about it. Pure: gh.ts fetches, run.ts prints.
import { tells } from "../gate/again.ts";

export type Check = { name: string; state: "pass" | "fail" | "pending" | "skipped"; url: string };
export type Thread = {
  id: string;
  path: string;
  line: number | null;
  /** The reviewer's own word for it (`critical`, `major`, `minor`, `nit`), else `-`. */
  severity: string;
  author: string;
  body: string;
  /** The last comment is by whoever runs this: answered, waiting for the reviewer or to be resolved. */
  answered: boolean;
  url: string;
};
export type Review = { author: string; state: string; head: string; body: string };
export type Pull = {
  number: number;
  url: string;
  head: string;
  mergeable: string;
  checks: Check[];
  threads: Thread[];
  reviews: Review[];
};

export const REVIEWER = "developerz-ai";

/** The reviewer writes the commit it read into its verdict. */
const reviewedHead = (body: string): string | undefined => /<!-- dz-reviewed-head: ([0-9a-f]{7,40}) -->/.exec(body)?.[1];

/** The reviewer's verdict on the newest commit; undefined while there is none. */
export function verdict(p: Pull): Review | undefined {
  return p.reviews.findLast(
    (r) => r.author === REVIEWER && reviewedHead(r.body) !== undefined && p.head.startsWith(reviewedHead(r.body) as string),
  );
}

/** `**critical · bug** text` opens a finding. */
export function severity(body: string): string {
  return /\*\*(critical|major|minor|nit)\b/i.exec(body)?.[1]?.toLowerCase() ?? "-";
}

/** Comments carry markers for tools and folded detail: what is left is what a person would read. */
export function readable(body: string): string {
  return body
    .replace(/<!--[\s\S]*?-->/g, "")
    .replace(/<details>[\s\S]*?<\/details>/g, "")
    .replace(/<\/?[a-z][^>]*>/gi, "")
    .replace(/\n{3,}/g, "\n\n")
    .trim();
}

export type Next = { done: boolean; lines: string[] };

/** What to do now. `done`: nothing is running, so waiting longer changes nothing. */
export function next(p: Pull): Next {
  const failed = p.checks.filter((c) => c.state === "fail");
  const pending = p.checks.filter((c) => c.state === "pending");
  const open = p.threads.filter((t) => !t.answered);
  const review = verdict(p);
  const lines: string[] = [];
  if (p.mergeable === "CONFLICTING") lines.push("conflicts with its base: merge the base branch and push");
  if (failed.length > 0) lines.push(`failed: ${failed.map((c) => c.name).join(", ")} (bin/pr failures)`);
  if (open.length > 0) lines.push(`${open.length} review thread(s) to answer (bin/pr threads)`);
  if (pending.length > 0) lines.push(`running: ${pending.map((c) => c.name).join(", ")}`);
  const isUnchecked = p.checks.every((c) => c.state === "skipped");
  if (isUnchecked) lines.push("no check of this commit has run yet");
  if (review === undefined) lines.push("no developerz.ai review of this commit yet");
  if (lines.length === 0) lines.push(`green, reviewed (${review?.state.toLowerCase().replace("_", " ")}), nothing open`);
  // A conflict or a red check is worth a push now; otherwise wait for the checks and the review.
  const actionable = p.mergeable === "CONFLICTING" || failed.length > 0;
  const isRead = review !== undefined && !isUnchecked;
  return { done: actionable || (pending.length === 0 && (isRead || open.length > 0)), lines };
}

const LOG_TAIL = 80;

/** What a failed job's log says of the failure: the output of the step that failed, without its passes and progress. */
export function failure(log: string): string[] {
  const lines = log
    .trimEnd()
    .split("\n")
    .map((l) => Bun.stripANSI(l.replace(/^\S+Z /, "")));
  const last = lines.findLastIndex((l) => l.startsWith("##[error]"));
  const end = last < 0 ? lines.length : last;
  // A step prints its command and environment in a group, then its output.
  const start = lines.slice(0, end).findLastIndex((l) => l.startsWith("##[endgroup]")) + 1;
  return lines
    .slice(start, end)
    .filter((l) => tells(l) && !l.startsWith("##["))
    .slice(-LOG_TAIL);
}
