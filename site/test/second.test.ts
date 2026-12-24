import { expect, test } from "bun:test";
import type { Unit } from "../../play/src/engine/protocol.ts";
import { begin } from "../../play/src/page/results.ts";
import { at, rounded, sentence, unmoved } from "../src/second.ts";

const unit = (name: string, kind: Unit["kind"]): Unit => ({ decl: `m.${name}`, name, kind, place: { file: "m.slg", from: 0, to: 0 } });

function results(...status: ("pass" | "fail")[]) {
  const all = begin({ stage: "ready", diagnostics: [], units: [unit("a_law", "law"), unit("one", "test"), unit("two", "test")] });
  for (const [i, verdict] of all.verdicts.entries()) {
    const { kind, decl } = verdict.unit;
    verdict.ran = { checks: [{ kind, decl, label: "", evidence: "", status: status[i] ?? "pass" }] };
    verdict.state = "done";
  }
  return all;
}

test("an answer stands where it came on the second, or at its end", () => {
  expect([0, 250, 1000, 4000].map(at)).toEqual([0, 25, 100, 100]);
  expect([0.2, 23.6, 999, 1500].map(rounded)).toEqual(["1 ms", "24 ms", "999 ms", "1.5 s"]);
});

test("an answer says what broke, and when", () => {
  expect(sentence({ found: "broken", ms: 23.6, results: results("fail") })).toBe("a_law broke 24 ms after your edit.");
  expect(sentence({ found: "broken", ms: 5, results: results("fail", "fail") })).toBe("a_law, one broke 5 ms after your edit.");
  expect(sentence({ found: "held", ms: 140, results: results() })).toBe("Everything held, 140 ms after your edit.");
});

test("the tests that did not notice are counted when every check is known", () => {
  const known = (...status: ("pass" | "fail")[]) => unmoved({ ...results(...status), finished: true });
  expect(known("fail")).toBe("2 tests still pass.");
  expect(known("fail", "fail")).toBe("1 test still passes.");
  expect(known("fail", "fail", "fail")).toBe("");
  expect(known("pass")).toBe("");
  expect(unmoved(results("fail"))).toBe("");
});
