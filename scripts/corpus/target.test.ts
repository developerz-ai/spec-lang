import { expect, it } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { JUDGE } from "./target.ts";

it("the verdict on an app goes by the judge that gave it, and by none of the judge's tests", () => {
  const text = (file: string) => readFileSync(join(import.meta.dir, file), "utf8");
  for (const file of ["target.ts", "mixed.ts", "process.ts", "runs.ts", "kills.ts", "every-kill.ts"]) expect(JUDGE).toContain(text(file));
  expect(JUDGE).not.toContain(text("target.test.ts"));
});
