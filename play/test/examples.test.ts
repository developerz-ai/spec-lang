// Every example runs in the WebAssembly interpreter as in the native one, check by check, and still makes its point.

import { beforeAll, describe, expect, test } from "bun:test";
import { mkdir, mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { Breaks } from "../src/engine/breaks.ts";
import { FIRST_TRACES } from "../src/engine/checker.ts";
import type { Interpreter } from "../src/engine/interpreter.ts";
import type { Check, Edit, Source } from "../src/engine/protocol.ts";
import { EXAMPLES } from "../src/page/examples.ts";
import { LESSONS } from "../src/page/lessons.ts";
import { checkBreaks, checkMends, checkOpened, checkRan, checkReplay } from "./shapes.ts";
import { interpreter } from "./wasm.ts";

const SLOW = 120_000;
let engine: Interpreter;
beforeAll(async () => {
  engine = await interpreter();
});

/** What both interpreters say of a check. The time it took is not part of it. */
type Said = Pick<Check, "kind" | "decl" | "label" | "status" | "evidence"> & {
  code?: string;
  message?: string;
  expected?: string;
  found?: string;
  notes?: string[];
};

function said(check: Omit<Check, "diagnostic"> & { diagnostic?: Partial<Said> | null }): Said {
  const { kind, decl, label, status, evidence, diagnostic: d } = check;
  const base = { kind, decl, label, status, evidence };
  return d ? { ...base, code: d.code, message: d.message, expected: d.expected, found: d.found, notes: d.notes } : base;
}

/** `spec-lang test --json` on the same files. */
async function native(files: Source[]): Promise<Said[]> {
  const binary = process.env.SPEC_LANG;
  if (!binary) throw new Error('SPEC_LANG names no binary: SPEC_LANG="$(bin/toolchain)", as play/bin/check does');
  const dir = await mkdtemp(join(tmpdir(), "play-"));
  try {
    for (const { path, text } of files) {
      await mkdir(dirname(join(dir, path)), { recursive: true });
      await Bun.write(join(dir, path), text);
    }
    const run = Bun.spawn([binary, "test", dir, "--json", "--no-cache"], { stdout: "pipe", stderr: "inherit" });
    const { result, diagnostics } = JSON.parse(await new Response(run.stdout).text());
    return result.checks.map((c: Omit<Check, "diagnostic"> & { diagnostic?: number }) =>
      said({ ...c, diagnostic: c.diagnostic === undefined ? null : diagnostics[c.diagnostic] }),
    );
  } finally {
    await rm(dir, { recursive: true });
  }
}

/** Names of the units with a check that does not pass. */
function broken(files: Source[], traces = 0): string[] {
  const { units } = engine.open(files);
  return units.filter((_, i) => engine.run(i, traces).checks.some((c) => c.status !== "pass")).map((u) => u.name);
}

/** Numbers from 0 to 1 that are the same for the same seed. */
function lots(seed: number): () => number {
  let state = seed;
  return () => {
    state = (Math.imul(state, 1_664_525) + 1_013_904_223) >>> 0;
    return state / 2 ** 32;
  };
}

function apply(files: Source[], edits: Edit[]): Source[] {
  return files.map((f) => {
    const own = edits.filter((e) => e.place.file === f.path).sort((a, b) => b.place.from - a.place.from);
    return { path: f.path, text: own.reduce((t, e) => t.slice(0, e.place.from) + e.text + t.slice(e.place.to), f.text) };
  });
}

function example(id: string) {
  const found = EXAMPLES.find((e) => e.id === id);
  if (!found) throw new Error(`no example ${id}`);
  return found;
}

describe.each([...EXAMPLES, ...LESSONS])("$id", ({ files }) => {
  test(
    "gives the native interpreter's answer to every check",
    async () => {
      const opened = engine.open(files);
      checkOpened(opened);
      expect({ stage: opened.stage, diagnostics: opened.diagnostics }).toEqual({ stage: "ready", diagnostics: [] });
      const here = opened.units.flatMap((_, i) => {
        const ran = engine.run(i);
        checkRan(ran);
        checkReplay(engine.replay(i));
        return ran.checks.map(said);
      });
      expect(here.length).toBeGreaterThan(0);
      expect(here).toEqual(await native(files));
    },
    SLOW,
  );
});

describe.each(EXAMPLES)("$id", ({ files, breakFirst }) => {
  test(
    "has wrong edits to offer, its own first one among them",
    () => {
      engine.open(files);
      const breaks = engine.breaks();
      checkBreaks(breaks);
      expect(breaks.length).toBeGreaterThan(0);
      if (breakFirst) expect(breaks.map((b) => b.does)).toContain(breakFirst);
    },
    SLOW,
  );
});

test(
  "of the lessons only two are red, on purpose",
  () => {
    const red = LESSONS.map((l) => [l.id, broken(l.files, FIRST_TRACES)] as const).filter(([, names]) => names.length > 0);
    expect(red).toEqual([
      ["lesson-4", ["more_never_costs_less"]],
      ["lesson-9", ["no_stamp_is_lost"]],
    ]);
    expect(LESSONS.every((l) => !l.files.some((f) => f.text.includes("//~")) && !l.prompt.includes("//"))).toBe(true);
  },
  SLOW,
);

describe("each example makes its point", () => {
  test.each([
    ["ledger", ["money_is_conserved"]],
    ["ledger-guarded", []],
    ["seats", ["sold_to_its_holder"]],
    ["leap", ["is_leap", "the_calendar_repeats"]],
    ["todo", []],
  ])(
    "%s: broken %j, known after the first few traces",
    (id, names) => {
      expect(broken(example(id).files, FIRST_TRACES)).toEqual(names);
    },
    SLOW,
  );

  test("ledger: money comes from paying oneself", () => {
    const opened = engine.open(example("ledger").files);
    const { replay } = engine.run(opened.units.findIndex((u) => u.kind === "law"));
    expect(replay?.steps.map((s) => s.call)).toEqual(["open(Bob, amount: 1)", "transfer(Bob, to: Bob, amount: 1)"]);
    expect(replay?.why?.sides.map((s) => s.value)).toEqual(["2", "1"]);
  });

  test.each([
    ["ledger", "`@guard(from != to else SamePerson)`, a new clause of ledger.transfer"],
    ["lesson-9", "`@guard(from != to else SamePerson)`, a new clause of two_cards.join"],
  ])("%s: the guard that is missing is found, and mends it", (id, does) => {
    const files = [...EXAMPLES, ...LESSONS].find((e) => e.id === id)?.files ?? [];
    const mends = engine.mends(engine.open(files).units.findIndex((u) => u.kind === "law"));
    checkMends(mends);
    expect(mends.map((m) => m.does)).toEqual([does]);
    expect(broken(apply(files, mends[0]?.edits ?? []))).toEqual([]);
  });

  test("ledger-guarded: only the law sees the guard go", () => {
    const { files, breakFirst } = example("ledger-guarded");
    engine.open(files);
    const first = engine.breaks().find((b) => b.does === breakFirst);
    expect(broken(apply(files, first?.edits ?? []), FIRST_TRACES)).toEqual(["money_is_conserved"]);
  });

  test(
    "ledger-guarded: some check catches every wrong edit",
    () => {
      const { files } = example("ledger-guarded");
      engine.open(files);
      const loads = engine.breaks().filter((_, i) => engine.tried(i) !== "refused");
      expect(loads.length).toBeGreaterThan(1);
      const missed = loads.filter((b) => broken(apply(files, b.edits), FIRST_TRACES).length === 0);
      expect(missed.map((b) => b.does)).toEqual([]);
    },
    SLOW,
  );

  // Of edits, not of seconds: a machine that is busy takes longer over each, and tries no more of them. Some of todo are
  // seen by no check, so an order can begin with several of those.
  test.each([
    ["ledger-guarded", 1],
    ["todo", 5],
  ])(
    "%s: in each of 100 drawn orders a check catches one of the first %d wrong edits",
    async (id, most) => {
      engine.open(example(id).files);
      const edits = engine.breaks();
      const answers = edits.map((_, i) => engine.tried(i));
      const tries = await Promise.all(
        Array.from({ length: 100 }, async (_, seed) => {
          let count = 0;
          const tried = async (i: number) => {
            count++;
            return answers[i];
          };
          await new Breaks(edits, tried, lots(seed)).next();
          return count;
        }),
      );
      expect(Math.max(...tries)).toBeLessThanOrEqual(most);
    },
    SLOW,
  );

  test("leap: the rule everybody knows makes it green", () => {
    const [file] = example("leap").files;
    const text = file?.text.replace("year mod 4 == 0;", "year mod 4 == 0 and (year mod 100 != 0 or year mod 400 == 0);") ?? "";
    expect(broken([{ path: "leap.slg", text }])).toEqual([]);
  });
});
