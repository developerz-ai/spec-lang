import { expect, test } from "bun:test";
import { wrong } from "./run.ts";

const stopped = { code: "E-RUNTIME", limit: "kept", decl: "map.few" };
const red = (of = {}, status = "fail") => ({
  code: 1,
  out: JSON.stringify({ result: { checks: [{ check: "map.few", status }] }, diagnostics: [{ ...stopped, ...of }] }),
  err: "",
});

test("a trace without an end is red, stopped for what its steps hold", () => {
  expect(wrong(red(), "map.few")).toBeUndefined();
  const line = JSON.stringify({ check: "map.few", status: "fail", diagnostic: stopped });
  expect(wrong({ code: 1, out: line, err: "" }, "map.few", "evaluator")).toBeUndefined();
  const others = [
    red({ limit: "turns" }),
    red({ code: "W-LINT-LAW-INERT" }),
    red({ decl: "map.many" }),
    red({}, "pass"),
    { ...red(), code: 0 },
    { ...red(), code: 2 },
    { ...red(), out: `{"result":{"checks":[]}} "limit":"kept"` },
  ];
  for (const other of others) expect(wrong(other, "map.few")).toMatch(/not stopped|no answer in JSON/);
});

test("the prover says that it does not know of the law, and nothing else will do", () => {
  const says = (level: string, code = 0, name = "runs.few") =>
    wrong({ code, out: JSON.stringify({ result: { laws: [{ name, level }] } }), err: "" }, "runs.few", "prover");
  expect(says("unknown")).toBeUndefined();
  for (const level of ["proven", "refuted", "bounded"]) expect(says(level)).toContain(`is ${level} and not unknown`);
  expect(says("unknown", 1)).toContain("exit 1");
  expect(says("unknown", 0, "runs.many")).toContain("is not there");
});

test("a law that holds is green, and was tried", () => {
  const says = (code: number, status: string, judged: number) => {
    const checks = [{ check: "dashboard.is_served", status, traces: { judged } }];
    return wrong({ code, out: JSON.stringify({ result: { checks } }), err: "" }, "dashboard.is_served", "sound");
  };
  expect(says(0, "pass", 16)).toBeUndefined();
  for (const other of [says(1, "pass", 16), says(0, "blocked", 16), says(0, "pass", 0)]) expect(other).toContain("not green");
  expect(wrong({ code: 0, out: '{"result":{"checks":[]}}', err: "" }, "dashboard.is_served", "sound")).toContain("not green");
});

test("a run that was ended, or said nothing, says why", () => {
  const ended = { code: 124, out: "", err: "...\nno answer in 4 GB of memory", ended: "memory" as const };
  expect(wrong(ended, "map.few")).toBe("no answer in 4 GB of memory");
  expect(wrong({ code: 134, out: "", err: "memory allocation of 96 bytes failed" }, "map.few")).toContain("exit 134");
});
