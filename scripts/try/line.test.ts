import { afterAll, expect, it } from "bun:test";
import { mkdtempSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { inLine } from "./line.ts";

const dir = mkdtempSync(join(tmpdir(), "line-"));
afterAll(() => rmSync(dir, { recursive: true }));

it("who came first has it first, and one that has ended holds nobody up", async () => {
  const path = join(dir, "lock");
  const seen: string[] = [];
  const told: number[] = [];
  const first = await inLine(path, () => {});
  writeFileSync(join(`${path}.line`, "000000000000001-1"), "999999999 0"); // no such process
  const come = async (name: string, at: number) => {
    const release = await inLine(path, (before) => name === "c" && told.push(before), at);
    seen.push(name);
    await Bun.sleep(5);
    release();
  };
  const all = [come("c", 3), come("a", 1), come("b", 2)];
  await Bun.sleep(300);
  expect(seen).toEqual([]);
  first();
  await Promise.all(all);
  expect(seen).toEqual(["a", "b", "c"]);
  expect(told.at(-1)).toBeLessThanOrEqual(1);
  expect(readdirSync(`${path}.line`)).toEqual([]);
});
