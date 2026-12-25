import { afterEach, describe, expect, it } from "bun:test";
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { FIRST } from "../lib/memory.ts";
import { BACK, sessionNice } from "../lib/share.ts";

const folder = mkdtempSync(join(tmpdir(), "start-"));
afterEach(() => rmSync(folder, { recursive: true, force: true }));

describe("the start of a session", () => {
  it("says once what each command of it runs first, so that memory running out ends commands and not the session", () => {
    const file = join(folder, "env");
    const start = () =>
      Bun.spawnSync([process.execPath, join(import.meta.dir, "start.ts")], { env: { ...process.env, CLAUDE_ENV_FILE: file } });
    expect([start().exitCode, start().exitCode]).toEqual([0, 0]);
    expect(readFileSync(file, "utf8").match(/oom_score_adj/g)).toHaveLength(1);
    const { exitCode, stdout } = Bun.spawnSync(["bash", "-euc", `. '${file}'; cat /proc/self/oom_score_adj 2> /dev/null || true`]);
    expect(exitCode).toBe(0);
    if (existsSync("/proc/self/oom_score_adj")) expect(Number(stdout.toString())).toBeGreaterThanOrEqual(FIRST);
    if (sessionNice() === undefined) return;
    // A session of its own, as each command of an agent has one. The kernel takes one change in a tenth of a second, from anybody.
    const own = `for i in {1..30}; do . '${file}'; grep -q 'nice ${BACK}$' /proc/self/autogroup && exit 0; sleep 0.13; done; exit 1`;
    expect(Bun.spawnSync(["setsid", "--wait", "bash", "-uc", own]).exitCode).toBe(0);
  });

  it("and a landing takes its full share again, for everybody waits for it, also when its tests start bin/slot", () => {
    if (sessionNice() === undefined) return;
    const share = JSON.stringify(join(import.meta.dir, "../lib/share.ts"));
    const slot = JSON.stringify(join(import.meta.dir, "../../bin/slot"));
    // More than once, for the kernel may refuse a change that comes right after another.
    const slots = `for (let i = 0; i < 6; i++) { await Bun.sleep(130); Bun.spawnSync([${slot}, "true"], { env: { ...process.env, SLOT_HELD: "1" } }); }`;
    const back = `import { fullShare, sessionNice } from ${share}; await fullShare(); ${slots} process.exit(sessionNice() === 0 ? 0 : 1)`;
    const own = `for i in {1..30}; do { echo ${BACK} > /proc/$$/autogroup; } 2> /dev/null && break; sleep 0.13; done; grep -q 'nice ${BACK}$' /proc/self/autogroup && '${process.execPath}' -e '${back}'`;
    expect(Bun.spawnSync(["setsid", "--wait", "bash", "-uc", own]).exitCode).toBe(0);
  });
});
