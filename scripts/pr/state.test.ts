import { describe, expect, it } from "bun:test";
import { next, type Pull, readable, severity, verdict } from "./state.ts";

const head = "5052ec143c8a9c75434c147d361fd740d467cfe5";
const review = (sha: string, state = "CHANGES_REQUESTED") => ({
  author: "developerz-ai",
  state,
  head: sha,
  body: `<!-- dz-reviewed-head: ${sha} -->\nNeeds changes.`,
});
const pull = (over: Partial<Pull> = {}): Pull => ({
  number: 1,
  url: "",
  head,
  mergeable: "MERGEABLE",
  checks: [{ name: "check", state: "pass", url: "" }],
  threads: [],
  reviews: [review(head, "COMMENTED")],
  ...over,
});
const thread = (answered: boolean) => ({ id: "T", path: "a.rs", line: 1, severity: "major", author: "x", body: "", answered, url: "" });

describe("a pull request's state", () => {
  it("is done when checks are green, the head is reviewed and no thread is open", () => {
    expect(next(pull())).toEqual({ done: true, lines: ["green, reviewed (commented), nothing open"] });
  });

  it("a review of an older commit is not a review of this one", () => {
    const p = pull({ reviews: [review("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")] });
    expect(verdict(p)).toBeUndefined();
    expect(next(p).done).toBe(false);
  });

  it("stops waiting at the first failure, while other checks still run", () => {
    const p = pull({
      checks: [
        { name: "docs", state: "fail", url: "" },
        { name: "rust-test", state: "pending", url: "" },
      ],
    });
    expect(next(p).done).toBe(true);
    expect(next(p).lines[0]).toBe("failed: docs (bin/pr failures)");
  });

  it("an answered thread is not work; an open one is", () => {
    expect(next(pull({ threads: [thread(true)] })).lines).toEqual(["green, reviewed (commented), nothing open"]);
    expect(next(pull({ threads: [thread(false)] })).lines).toEqual(["1 review thread(s) to answer (bin/pr threads)"]);
  });

  it("reads severity and drops markers and folded detail", () => {
    const body = "<!-- id: 9 -->**major · correctness** The sum wraps.\n<details><summary>more</summary>long</details>";
    expect(severity(body)).toBe("major");
    expect(readable(body)).toBe("**major · correctness** The sum wraps.");
  });
});
