import { describe, expect, it } from "bun:test";
import { LEGS, type Leg, parts, select } from "./legs.ts";
import { type Item, redOf, soonest, together } from "./together.ts";

const legs = (...names: string[]): Leg[] => select(names);
const names = (items: Item[]) => items.map((i) => [i.name, ...i.legs.map((l) => l.name)]);

describe("the tests of several legs", () => {
  it("run as one; one leg's own, and a part of a leg, as they are", () => {
    const due = legs("docs", "rust-ir", "rust-lint", "rust-emit-cpp", "rust-runtimes");
    const items = together(due);
    expect(names(items)).toEqual([
      ["rust-tests", "rust-ir", "rust-emit-cpp", "rust-runtimes"],
      ["docs", "docs"],
      ["rust-lint", "rust-lint"],
    ]);
    const [run] = items[0]?.run ?? [];
    for (const l of due.filter((l) => l.tests)) for (const c of l.tests?.crates ?? []) expect(run).toContain(`-p spec-lang-${c}`);
    expect(run).toContain("| ((package(spec-lang-emit-rust) | package(spec-lang-emit-cpp)) & binary(runtime))'");
    expect(names(together(legs("docs", "rust-ir")))).toEqual([
      ["docs", "docs"],
      ["rust-ir", "rust-ir"],
    ]);
    const cut = parts(select(["rust-lir"])[0] as Leg);
    expect(together(cut)).toEqual(cut.map((l) => ({ name: l.name, legs: [l], run: l.run })));
    expect(together(LEGS).flatMap((i) => i.legs)).toHaveLength(LEGS.length);
    // One whose number is not written down yet: that of a run of several would be nobody's.
    const some = legs("rust-ir", "rust-emit-cpp", "rust-verbs");
    expect(together(some, (l) => l.name !== "rust-ir").map((i) => i.legs.map((l) => l.name))).toEqual([
      ["rust-emit-cpp", "rust-verbs"],
      ["rust-ir"],
    ]);
  });

  it("are red by what failed in each, and all of them when the run does not say", () => {
    const [item] = together(legs("rust-ir", "rust-emit-cpp", "rust-runtimes", "rust-verbs")) as [Item];
    const red = (log: string) => redOf(item, log).map(({ leg, failed }) => [leg.name, ...failed]);
    const ran = (n: number) => `     Summary [  45.176s] ${n} tests run: ${n - 3} passed, 3 failed, 0 skipped\n`;
    const summary = ran(9_999);
    const failed = ["ir a::b", "emit-cpp::runtime wraps", "verbs::edges a_table"]
      .map((t) => `        FAIL [   0.1s] (3/9) spec-lang-${t}\n`)
      .join("");
    expect(red(failed + summary)).toEqual([
      ["rust-ir", "ir a::b"],
      ["rust-runtimes", "emit-cpp::runtime wraps"],
      ["rust-verbs", "verbs::edges a_table"],
    ]);
    const all = [["rust-ir"], ["rust-emit-cpp"], ["rust-runtimes"], ["rust-verbs"]];
    expect(red(failed)).toEqual(all);
    expect(red("error: could not compile `spec-lang-ir`\n")).toEqual(all);
    expect(red(`        FAIL [   0.1s] (3/9) spec-lang-lir x\n${summary}`)).toEqual(all);
    // Far fewer than there were: those that are missing may be of a leg in which nothing failed, so none is green.
    expect(red(failed + ran(9))).toEqual([
      ["rust-ir", "ir a::b"],
      ["rust-emit-cpp"],
      ["rust-runtimes", "emit-cpp::runtime wraps"],
      ["rust-verbs", "verbs::edges a_table"],
    ]);
  });
});

describe("the order of the legs", () => {
  const of = (name: string, seconds: number, tools: Leg["tools"] = []): Item => {
    return { name, legs: [{ name, seconds, tools, area: "src", about: "", inputs: [], run: [] }], run: [] };
  };
  const items = [of("tests", 90), of("judge", 30, ["compiler"]), of("lint", 5), of("layout", 1, ["compiler"]), of("docs", 4)];

  it("is the shortest first, those that wait for the compiler last, and the longest beside them where there is room", () => {
    const order = (atOnce: number, last: (leg: Leg) => number | undefined = () => undefined) =>
      soonest(items, atOnce, last).map((i) => i.name);
    expect(order(1)).toEqual(["docs", "lint", "tests", "layout", "judge"]);
    expect(order(2)).toEqual(["tests", "docs", "lint", "layout", "judge"]);
    expect(order(2, (l) => (l.name === "docs" ? 99_000 : undefined))).toEqual(["docs", "lint", "tests", "layout", "judge"]);
    expect(soonest([], 2, () => undefined)).toEqual([]);
  });
});
