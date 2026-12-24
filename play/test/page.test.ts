// The parts of the page that only compute.

import { describe, expect, test } from "bun:test";
import type { Cell, Diagnostic, Replay, Step, Unit, World } from "../src/engine/protocol.ts";
import { annotate } from "../src/page/annotate.ts";
import { moved } from "../src/page/editor.ts";
import { lines, tokens } from "../src/page/highlight.ts";
import { begin, search, worst } from "../src/page/results.ts";
import { fromFragment, LIMIT, toFragment } from "../src/page/share.ts";
import { firstLook, moments } from "../src/page/trace.ts";
import { compare } from "../src/page/worlds.ts";

const place = { file: "m.slg", from: 0, to: 0 };
const cell = (name: string, holds: Cell["holds"], ...rows: [string | undefined, string][]): Cell => ({
  owner: "m",
  name,
  holds,
  rows: rows.map(([key, text]) => ({ key, value: { text } })),
});

describe("a link", () => {
  test("carries every file, whatever is in them", async () => {
    const files = [
      { path: "todo/board.slg", text: 'rule a() = { out.line("é😀\\n"); }\n' },
      { path: "m.slg", text: "" },
    ];
    const fragment = await toFragment(files);
    expect(fragment).toMatch(/^#p1=[\w-]+$/);
    expect(await fromFragment(fragment)).toEqual(files);
  });

  test("that is no program is refused", async () => {
    expect(await fromFragment("#ledger")).toBeNull();
    expect(fromFragment("#p1=AAAA")).rejects.toThrow();
    for (const files of [[], [{ path: "../m.slg", text: "" }], [{ path: "m.txt", text: "" }]]) {
      expect(fromFragment(await toFragment(files))).rejects.toThrow("the link holds no program");
    }
  });

  test("cannot unpack to more than the limit", async () => {
    const fragment = await toFragment([{ path: "m.slg", text: "a".repeat(LIMIT + 1) }]);
    expect(fragment.length).toBeLessThan(5000);
    expect(fromFragment(fragment)).rejects.toThrow("more than");
  });
});

describe("colours", () => {
  const source = '// a "note"\n@guard(x in s else E) pub rule f(n: 1..=40) = { t.event; "a \\" b"; }\n"open';
  const kind = (word: string) => tokens(source).find((t) => t.text === word)?.kind;

  test("lose no character", () => {
    expect(
      tokens(source)
        .map((t) => t.text)
        .join(""),
    ).toBe(source);
    const rows = lines(source).map((row) => row.map((t) => t.text).join(""));
    expect(rows.join("\n")).toBe(source);
  });

  test("know a word from a member and a number from a range", () => {
    expect([kind("rule"), kind("event"), kind("E"), kind("@guard"), kind("1"), kind("40")]).toEqual([
      "word",
      "plain",
      "type",
      "note",
      "number",
      "number",
    ]);
    expect(kind('"a \\" b"')).toBe("text");
  });
});

describe("two worlds", () => {
  test("differ by key in a map, by value in a set", () => {
    const before = [cell("m", "map", ["1", "a"], ["2", "b"], ["10", "c"]), cell("s", "set", [undefined, "x"])];
    const after = [cell("m", "map", ["2", "B"], ["10", "c"], ["11", "d"]), cell("s", "set", [undefined, "y"])];
    const changes = compare(before, after).map((c) => c.rows.map((r) => [r.key, r.change]));
    expect(changes).toEqual([
      [
        ["1", "removed"],
        ["2", "changed"],
        ["10", "same"],
        ["11", "added"],
      ],
      [
        [undefined, "added"],
        [undefined, "removed"],
      ],
    ]);
  });

  test("need not have the same places", () => {
    const sent = cell("sent", "list", ["0", "hi"]);
    expect(compare([], [sent])[0]?.rows[0]?.change).toBe("added");
    expect(compare([sent], [])[0]?.rows[0]?.change).toBe("removed");
  });
});

describe("a replay", () => {
  const world = (n: string): World => [cell("n", "one", [undefined, n])];
  const step = (call: string, to: string, broke: boolean): Step => ({
    call,
    place,
    reply: { ok: true, text: "()" },
    inside: [
      { text: "first;", place, world: world("7") },
      { text: "last;", place, world: world(to) },
    ],
    world: world(to),
    lead: false,
    broke,
  });
  const replay: Replay = { from: "initial", start: world("0"), steps: [step("a()", "1", false), step("b()", "2", true)], with: [] };

  test("is its start, each call, and each statement inside it, each between two worlds", () => {
    const seen = moments(replay).map((m) => [m.says, m.before[0]?.rows[0]?.value.text, m.after[0]?.rows[0]?.value.text]);
    expect(seen).toEqual([
      ["the initial world", "0", "0"],
      ["a()", "0", "1"],
      ["first;", "0", "7"],
      ["last;", "7", "1"],
      ["b()", "1", "2"],
      ["first;", "1", "7"],
      ["last;", "7", "2"],
    ]);
  });

  test("opens at the call that broke it", () => {
    expect(firstLook(replay)).toBe(4);
  });
});

describe("results", () => {
  const unit = (name: string, kind: Unit["kind"]): Unit => ({ decl: `m.${name}`, name, kind, place });
  const found: Diagnostic = { severity: "failure", code: "F-TEST", message: "`a` gave 1", place, found: "1", fixes: [], notes: [] };
  const results = begin({ stage: "ready", diagnostics: [], units: [unit("t", "test"), unit("l", "law"), unit("ok", "law")] });
  for (const [i, status] of (["fail", "fail", "pass"] as const).entries()) {
    const verdict = results.verdicts[i];
    if (!verdict) continue;
    const diagnostic = status === "fail" ? found : undefined;
    verdict.ran = { checks: [{ kind: verdict.unit.kind, decl: verdict.unit.decl, label: "", status, evidence: "", diagnostic }] };
    verdict.state = "done";
  }

  test("put a broken law before a broken test, and what the reader chose before both", () => {
    expect(worst(results, null)?.unit.name).toBe("l");
    expect(worst(results, "m.t")?.unit.name).toBe("t");
    expect(worst(results, "m.ok")?.unit.name).toBe("l");
  });

  test("are written into the file they speak of, and no other", () => {
    const act = { mend: () => {}, breakIt: () => {} };
    const view = { results, wanted: null, tour: null, moment: 0, broke: null, invite: null, found: null };
    const here = annotate(view, "m.slg", act);
    expect(here.lenses.map((l) => l.text)).toEqual(["gave 1", "gave 1"]);
    expect(here.statuses.map((s) => s.tone)).toEqual(["bad", "bad", "good"]);
    const saw = ["n > 1: 1 > 1", "even(n): false"];
    const red: Diagnostic = { ...found, found: undefined, saw };
    const opened = begin({ stage: "check", diagnostics: [red], units: [] });
    expect(annotate({ ...view, results: opened }, "m.slg", act).lenses.map((l) => l.text)).toEqual([saw.join(", ")]);
    expect(annotate(view, "other.slg", act)).toEqual({ marks: [], lenses: [], statuses: [] });
  });

  test("say how the search went", () => {
    const notes = ["trace 0 of 200, seed 9 (base seed 0)"];
    expect(search({ ...found, counterexample: { shrunk: [50, 2] }, notes })).toEqual({ trace: 1, from: 50 });
    expect(search(found)).toBeNull();
  });
});

test("signs move with their lines", () => {
  const sign = (at: number) => ({ at, tone: "good" as const, title: "" });
  const at = (before: string, after: string) => moved([sign(1), sign(5)], before, after).map((s) => s.at);
  expect(at("ab\ncde", "ab\n\ncde")).toEqual([1, 6]);
  expect(at("ab\ncde", "ab\nce")).toEqual([1, 4]);
  expect(at("ab\ncde", "")).toEqual([0, 0]);
});
