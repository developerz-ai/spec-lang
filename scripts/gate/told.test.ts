// What a job of the queue's run tells, from what `bin/check --result` wrote on its runner.
import { afterAll, expect, it } from "bun:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { told } from "./told.ts";

const dir = mkdtempSync(join(tmpdir(), "told-"));
afterAll(() => rmSync(dir, { recursive: true }));

it("a job tells what is red with its log, what was mended with its text, and nothing when all is as it was", () => {
  const says = (result: object) => {
    writeFileSync(join(dir, "result.json"), JSON.stringify({ red: [], flaky: [], mended: [], ...result }));
    return told(join(dir, "result.json"), dir);
  };
  const log = join(dir, "a.log");
  writeFileSync(log, "why\n");
  writeFileSync(join(dir, "refused"), "ts E-X\n");
  expect(says({ asked: ["a"] })).toBeUndefined();
  expect(says({ flaky: ["x::y a_test"] })).toEqual({ red: [], flaky: ["x::y a_test"], mended: {} });
  expect(says({ red: [{ leg: "a.1of2", failed: ["x"], log }], mended: ["refused", "gone"] })).toEqual({
    red: [{ leg: "a.1of2", failed: ["x"], log: "why\n" }],
    flaky: [],
    mended: { refused: "ts E-X\n", gone: null },
  });
});
