import { describe, expect, it } from "bun:test";
import { mkdtempSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { lock } from "../lib/lock.ts";
import { Pool, shards } from "./pool.ts";
import { capture } from "./process.ts";
import { against } from "./target.ts";
import { parseStat } from "./usage.ts";

describe("the pool", () => {
  it("starts the most expensive first and never runs more than its slots", async () => {
    const pool = new Pool(2);
    const started: number[] = [];
    let now = 0;
    let most = 0;
    const work = (cost: number) =>
      pool.run(cost, async () => {
        started.push(cost);
        most = Math.max(most, ++now);
        await Bun.sleep(1);
        now--;
        return cost;
      });
    expect(await Promise.all([1, 5, 3, Number.POSITIVE_INFINITY, 2].map(work))).toEqual([1, 5, 3, Number.POSITIVE_INFINITY, 2]);
    expect(started).toEqual([Number.POSITIVE_INFINITY, 5, 3, 2, 1]);
    expect(most).toBe(2);
  });

  it("goes on after a job that fails", async () => {
    const pool = new Pool(1);
    const bad = pool.run(2, async () => {
      throw new Error("no");
    });
    const good = pool.run(1, async () => "yes");
    expect(bad).rejects.toThrow("no");
    expect(await good).toBe("yes");
  });

  it("shards a long program, and no more than it has checks or the pool has slots", () => {
    expect(shards(undefined, 50, 8, 3)).toBe(1);
    expect(shards(0.4, 50, 8, 3)).toBe(1);
    expect(shards(10, 50, 8, 3)).toBe(4);
    expect(shards(10, 2, 8, 3)).toBe(2);
    expect(shards(1000, 50, 8, 3)).toBe(8);
  });
});

describe("a command", () => {
  // Far off for what is tested, near enough that a limit which does not work turns a test red.
  const far = { cpu: 60, idle: 60, clock: 40 };
  // Should nothing end it, the shell does.
  const compute = "ulimit -t 50; while :; do :; done";

  it("that computes for ever is ended by the processor time of all it started", async () => {
    const ran = await capture(["bash", "-c", `echo started; (${compute}) & (${compute}) & wait`], { ...far, cpu: 1 });
    expect([ran.code, ran.ended, ran.out]).toEqual([124, "cpu", "started\n"]);
    expect(ran.err).toBe("no answer in 1 s of processor time");
    expect(ran.cost.cpu).toBeGreaterThanOrEqual(1);
  }, 120_000);

  it("that takes more and more memory is ended by what it and all it started hold", async () => {
    const holds = "echo started >&2; { head -c 300000000 /dev/zero; sleep 90; } | tail";
    const ran = await capture(["bash", "-c", holds], { ...far, memory: 0.2 });
    expect([ran.code, ran.ended, ran.err]).toEqual([124, "memory", "started\n\nno answer in 0.2 GB of memory"]);
  }, 120_000);

  it("that waits for ever is ended, with everything it started, because it uses no processor", async () => {
    const ran = await capture(["bash", "-c", "echo started; sleep 90 & sleep 90"], { ...far, idle: 2 });
    expect([ran.code, ran.ended, ran.out]).toEqual([124, "idle", "started\n"]);
    expect(ran.err).toBe("no answer, and 2 s without using the processor: it waits for what does not come");
    expect(ran.cost.wall).toBeLessThan(60);
  }, 120_000);

  it("that gets on and is ended by the clock did not fail to answer", async () => {
    const ran = await capture(["bash", "-c", compute], { ...far, clock: 2 });
    expect([ran.code, ran.ended]).toEqual([124, "clock"]);
    expect(ran.err).toMatch(/^the machine was busy: \d+\.\d s of processor time in 2 s by the clock, which ended it$/);
  }, 120_000);

  it("is known by its group, whatever its name is", () => {
    const line = "4242 (a) b (c) S 1 4240 4240 0 -1 4194560 1 2 3 4 150 50 1000 300 20 0 1 0 99 0 3";
    expect(parseStat(line)).toEqual({ group: 4240, seconds: 15, bytes: 12_288 });
  });

  it("gives its code, its output and what it cost", async () => {
    const ran = await capture(["bash", "-c", "echo a; echo b >&2; for i in {1..20000}; do :; done; exit 3"]);
    expect([ran.code, ran.out, ran.err]).toEqual([3, "a\n", "b\n"]);
    expect(ran.cost.cpu).toBeGreaterThan(0);
  });
});

describe("the lock", () => {
  it("waits for a live holder, and takes over from a dead one", async () => {
    const dir = mkdtempSync(join(tmpdir(), "corpus-lock-"));
    const path = join(dir, "rust");
    const waited: number[] = [];
    const release = await lock(path, (pid) => waited.push(pid));
    const second = lock(path, (pid) => waited.push(pid));
    await Bun.sleep(20);
    expect(waited).toEqual([process.pid]);
    release();
    (await second)();
    const gone = Bun.spawn(["true"]);
    await gone.exited;
    writeFileSync(path, String(gone.pid));
    (await lock(path, (pid) => waited.push(pid)))();
    expect(waited).toEqual([process.pid]);
    rmSync(dir, { recursive: true });
  });

  it("is had by one process at a time, when many find it dead at once", async () => {
    const dir = mkdtempSync(join(tmpdir(), "corpus-lock-"));
    const path = join(dir, "rust");
    // Each round leaves a dead process's lock, as a run that was killed does, and all of them go for it together.
    const waiter = `
      const { lock } = await import(${JSON.stringify(join(import.meta.dir, "../lib/lock.ts"))});
      const { mkdirSync, rmdirSync, writeFileSync } = await import("node:fs");
      while (Date.now() < Number(process.argv[1])) {}
      const release = await lock(${JSON.stringify(path)}, () => {});
      mkdirSync(${JSON.stringify(join(dir, "inside"))});
      await Bun.sleep(5);
      rmdirSync(${JSON.stringify(join(dir, "inside"))});
      release();`;
    const gone = Bun.spawn(["true"]);
    await gone.exited;
    for (let round = 0; round < 3; round++) {
      writeFileSync(path, String(gone.pid));
      const start = String(Date.now() + 400);
      const all = Array.from({ length: 8 }, () => Bun.spawn([process.execPath, "-e", waiter, start], { stderr: "pipe" }));
      const said = await Promise.all(all.map((p) => new Response(p.stderr).text()));
      expect(said).toEqual(all.map(() => ""));
    }
    expect(readdirSync(dir)).toEqual([]);
    rmSync(dir, { recursive: true });
  }, 60_000);
});

describe("a side that answered", () => {
  const passes = (digest: string) => new Map([["m.t", { status: "pass" as const, digest }]]);

  it("is judged by the engine", () => {
    expect(against(passes("a"), passes("a"), "ruby", "ran")).toEqual({ name: "ruby", problems: [], outcome: "ran", compared: 1 });
    expect(against(passes("a"), passes("b"), "ruby", "known").problems).toHaveLength(1);
  });

  it("is not judged when the engine is not: that is neither agreement nor disagreement", () => {
    const side = against(undefined, passes("a"), "ruby", "ran");
    expect([side.outcome, side.problems[0]]).toEqual(["unjudged", "not judged"]);
  });
});
