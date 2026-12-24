import { afterEach, describe, expect, it } from "bun:test";
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { FIRST } from "../lib/memory.ts";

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
  });
});
