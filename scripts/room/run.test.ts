import { expect, test } from "bun:test";
import { wrong } from "./run.ts";

test("a trace without an end was stopped for what its steps hold, and a long one was not", () => {
  const ran = { code: 1, out: '{"diagnostics":[{"code":"E-RUNTIME","limit":"kept"}]}', err: "" };
  expect(wrong(ran)).toBeUndefined();
  expect(wrong({ ...ran, out: '{"diagnostics":[{"code":"E-RUNTIME","limit":"turns"}]}' })).toContain("not stopped");
  expect(wrong({ code: 124, out: "", err: "...\nno answer in 4 GB of memory", ended: "memory" })).toBe("no answer in 4 GB of memory");
  expect(wrong({ ...ran, out: '{"result":{"laws":[{"name":"runs.few","level":"unknown"}]}}' }, "prover")).toBeUndefined();
  expect(wrong({ ...ran, out: '{"result":{"laws":[]}}' }, "prover")).toContain("nothing is said");
  expect(wrong({ ...ran, code: 0, out: '{"result":{"checks":[]}}' }, "sound")).toBeUndefined();
  expect(wrong(ran, "sound")).toContain("a law that holds is red");
  expect(wrong({ code: 134, out: "", err: "memory allocation of 96 bytes failed" })).toContain("exit 134");
});
