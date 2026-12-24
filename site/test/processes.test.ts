import { expect, test } from "bun:test";
import { descendants, ended } from "./processes.ts";

test("the wait for a process ends with it, or when the time is over", async () => {
  const child = Bun.spawn(["sleep", "60"]);
  expect(descendants(process.pid)).toContain(child.pid);
  await expect(ended([child.pid], 50)).rejects.toThrow(`still there after 50 ms: ${child.pid}`);
  child.kill();
  await child.exited;
  await ended([child.pid], 0);
});
