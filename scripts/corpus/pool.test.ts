import { describe, expect, it } from "bun:test";
import { mkdtempSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { lock } from "./lock.ts";
import { Pool, shards } from "./pool.ts";
import { capture } from "./process.ts";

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
  it("that gives no answer is ended with everything it started, and says so", async () => {
    const ran = await capture(["bash", "-c", "echo started; sleep 60 & sleep 60"], 0.3);
    expect(ran.code).toBe(124);
    expect(ran.out).toBe("started\n");
    expect(ran.err).toBe("no answer in 0.3 s");
    expect(ran.cost.wall).toBeLessThan(30);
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
      const { lock } = await import(${JSON.stringify(join(import.meta.dir, "lock.ts"))});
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
