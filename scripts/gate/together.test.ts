import { describe, expect, it } from "bun:test";
import { LEGS, type Leg, parts, select } from "./legs.ts";
import { type Item, redOf, together } from "./together.ts";

const legs = (...names: string[]): Leg[] => select(names);
const names = (items: Item[]) => items.map((i) => [i.name, ...i.legs.map((l) => l.name)]);

describe("the tests of several legs", () => {
  it("run as one, before everything else; one leg's own, and a part of a leg, as they are", () => {
    const due = legs("docs", "rust-ir", "rust-lint", "rust-printers", "rust-runtimes");
    const items = together(due);
    expect(names(items)).toEqual([
      ["rust-tests", "rust-ir", "rust-printers", "rust-runtimes"],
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
  });

  it("are red by what failed in each, and all of them when the run does not say", () => {
    const [item] = together(legs("rust-ir", "rust-printers", "rust-runtimes", "rust-verbs")) as [Item];
    const red = (log: string) => redOf(item, log).map(({ leg, failed }) => [leg.name, ...failed]);
    const summary = "     Summary [  45.176s] 3 tests run: 0 passed, 3 failed, 0 skipped\n";
    const failed = ["ir a::b", "emit-cpp::runtime wraps", "verbs::edges a_table"]
      .map((t) => `        FAIL [   0.1s] (3/9) spec-lang-${t}\n`)
      .join("");
    expect(red(failed + summary)).toEqual([
      ["rust-ir", "ir a::b"],
      ["rust-runtimes", "emit-cpp::runtime wraps"],
      ["rust-verbs", "verbs::edges a_table"],
    ]);
    const all = [["rust-ir"], ["rust-printers"], ["rust-runtimes"], ["rust-verbs"]];
    expect(red(failed)).toEqual(all);
    expect(red("error: could not compile `spec-lang-ir`\n")).toEqual(all);
    expect(red(`        FAIL [   0.1s] (3/9) spec-lang-lir x\n${summary}`)).toEqual(all);
  });
});
