import { expect, it } from "bun:test";
import { report } from "./report.ts";

const job = (name: string, seconds: number, conclusion = "success") => ({
  name,
  conclusion,
  started_at: new Date(0).toISOString(),
  completed_at: new Date(seconds * 1000).toISOString(),
});

it("the report of a run has what is red first with its command, then the longest, and what was trusted", () => {
  const jobs = [
    job("scope", 9),
    job("rust-ir", 60),
    job("corpus-ts.1of2", 40, "failure"),
    { ...job("rust-cli", 70), html_url: "https://x/1" },
    job("after", 0, "skipped"),
    job("check", 3),
  ];
  expect(report(jobs, ["docs", "play"]).split("\n")).toEqual([
    "| | Job | Seconds | Again, here |",
    "|---|---|---|---|",
    "| ✗ | corpus-ts.1of2 | 40 | `bin/check corpus-ts.1of2` |",
    "| ✔ | [rust-cli](https://x/1) | 70 |  |",
    "| ✔ | rust-ir | 60 |  |",
    "| ✔ | scope | 9 |  |",
    "",
    "Green already for what they read, and not run: `docs`, `play`",
  ]);
  expect(report([job("docs", 1)], [])).not.toContain("Green already");
});
