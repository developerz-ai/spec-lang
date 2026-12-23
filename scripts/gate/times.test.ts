import { describe, expect, it } from "bun:test";
import { compared, median, type Timed, timed, times } from "./times.ts";

const run = (seconds: number, jobs: Record<string, number>): Timed => ({
  seconds,
  jobs: Object.entries(jobs).map(([name, seconds]) => ({ name, seconds })),
});

describe("how long a run took", () => {
  it("is from its start to the end of its last leg", () => {
    const at = (s: number) => new Date(1e12 + s * 1000).toISOString();
    const job = (name: string, from: number, to: number, conclusion = "success") => ({
      name,
      conclusion,
      started_at: at(from),
      completed_at: at(to),
    });
    const jobs = [
      job("scope", 4, 20),
      job("rust-ir", 22, 90, "failure"),
      job("after", 90, 95, "skipped"),
      job("check", 92, 96),
      job("tidy", 92, 130),
    ];
    expect(timed({ run_started_at: at(0) }, jobs)).toEqual(run(90, { scope: 16, "rust-ir": 68 }));
    expect(timed({ run_started_at: at(0) }, [])).toEqual(run(0, {}));
  });

  it("is said beside the median of the runs before, with the job that grew most", () => {
    expect([median([3]), median([5, 1, 9]), median([1, 2, 4, 9])]).toEqual([3, 5, 3]);
    const before = [run(100, { a: 50, b: 90 }), run(110, { a: 52, b: 80 }), run(300, { a: 54, b: 70, c: 1 })];
    expect(compared(run(121, { a: 70, b: 95, c: 99 }), before)).toBe(
      "the last leg ended after 121 s, median of the last 3: 110 s (+10 %); grew most: a, 70 s, 18 more than its median",
    );
    expect(compared(run(99, { a: 50 }), before)).toBe("the last leg ended after 99 s, median of the last 3: 110 s (-10 %)");
    expect(compared(run(99, { a: 50 }), [])).toBe("the last leg ended after 99 s; no earlier run of this branch to compare with");
  });

  it("asks for the runs of the same branch that were green before this one", async () => {
    const asked: string[] = [];
    const start = "2026-01-01T00:00:00Z";
    const says = await times(async (path) => {
      asked.push(path);
      if (path.includes("/jobs")) {
        const end = path.startsWith("actions/runs/7/") ? "2026-01-01T00:02:00Z" : "2026-01-01T00:01:00Z";
        return { jobs: [{ name: "a", conclusion: "success", started_at: start, completed_at: end }] };
      }
      const of = (id: number) => ({ id, head_branch: "x", run_started_at: start });
      return path.includes("/workflows/") ? { workflow_runs: [8, 7, 6, 5].map(of) } : of(7);
    }, 7);
    expect(says).toBe("the last leg ended after 120 s, median of the last 2: 60 s (+100 %)");
    expect(asked.filter((p) => p.includes("/jobs")).sort()).toEqual([5, 6, 7].map((n) => `actions/runs/${n}/jobs?per_page=100`));
    expect(asked[1]).toContain("branch=x&status=success");
  });
});
