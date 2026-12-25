import { expect, test } from "bun:test";
import { golden, parting, shard } from "./same.ts";
import { askable, calls, changed, questions, theEnd } from "./verbs.ts";

test("a program of golden/ is a directory with a source, however deep that lies", () => {
  const files = [
    "src/golden/E-A/one/main.slg",
    "src/golden/E-A/one/more/b.slg",
    "src/golden/E-A/one/out.txt",
    "src/golden/README.md",
    "src/corpus/a/main.slg",
  ];
  expect(golden(files)).toEqual(["src/golden/E-A/one"]);
});

test("where two replies part is shown with what stands around it", () => {
  expect(parting("pass a\npass b", "pass a\nfail b")).toBe("  was  ..pass a\\npass b..\n  now  ..pass a\\nfail b..");
  expect(parting("ab", "abc")).toContain("abc");
});

test("every program is in one shard, and a wrong one is said", () => {
  const all = ["a", "b", "c", "d", "e"];
  expect([shard(all, "1/2"), shard(all, "2/2"), shard(all, undefined)]).toEqual([["a", "c", "e"], ["b", "d"], all]);
  for (const wrong of ["0/2", "3/2", "2", "x/y"]) expect(() => shard(all, wrong)).toThrow("not I/N");
});

test("each fn and rule is asked for its edges, each hole for its bodies, each module for its story", () => {
  const decls = [
    { decl: "shop.till.pay", kind: "rule" },
    { decl: "shop.sum", kind: "fn" },
    { decl: "shop.Coin", kind: "type" },
  ];
  const all = questions("p", decls, ["how"], {}).map((q) => q.args.join(" "));
  expect(all.filter((q) => q.startsWith("edges")).map((q) => q.split(" ")[2])).toEqual(["shop.till.pay", "shop.sum"]);
  expect(all.filter((q) => q.startsWith("fill"))).toEqual(["fill p how --json"]);
  expect(all.find((q) => q.startsWith("story"))).toStartWith("story p shop shop.till --json");
  expect(all.some((q) => q.startsWith("diff"))).toBe(false);
});

test("a program differs from its neighbour in one place, and not in a comment", () => {
  expect(changed("// 1 <= 2\nfn f(n: Int) -> Bool = n <= 2;\nfn g() -> Int = 2;\n")).toBe(
    "// 1 <= 2\nfn f(n: Int) -> Bool = n < 2;\nfn g() -> Int = 2;\n",
  );
  expect(changed("fn next(n: Int) -> Int = n + 1;")).toBe("fn next(n: Int) -> Int = n - 1;");
  expect(changed("fn no() -> Bool = false;")).toBeUndefined();
});

test("a question is left out by its name, and a name that no question has is said", () => {
  const all = questions("p", [{ decl: "m.f", kind: "fn" }], [], { changed: "tmp/p" });
  const verbs = (leftOut: string[]) => askable("p", all, { p: leftOut }).map((q) => q.args.join(" "));
  expect(askable("other", all, { p: ["ask"] })).toEqual(all);
  expect(all.length - verbs(["ask", "test --mutate", "diff"]).length).toBe(3);
  expect(verbs(["test --mutate"]).filter((q) => q.startsWith("test")).length).toBe(3);
  expect(() => verbs(["asks"])).toThrow("which nobody asks");
});

test("what needs something beside the program is asked where that is there, and edit writes nothing", () => {
  const decls = [{ decl: "shop.till.pay", kind: "rule" }];
  const beside = { changed: "c", repository: "r", log: "l" };
  const all = questions("p", decls, [], beside, { decl: "shop.till.pay", source: "rule pay() = {}" }).map(({ args }) => args);
  const of = (verb: string) => all.filter(([first]) => first === verb).map((args) => args.join(" "));
  expect(of("edit").map((q) => q.slice(0, 41))).toEqual(
    ["edit p --rename shop.till.pay --to pay_too", "edit p --replace shop.till.pay --with rule"].map((q) => q.slice(0, 41)),
  );
  expect(of("edit").every((q) => q.includes(" --dry-run "))).toBe(true);
  expect([of("land")[0]?.slice(0, 11), of("retrace")]).toEqual(["land HEAD r", ["retrace l p --json"]]);
  const alone = questions("p", decls, [], {}).map(({ args }) => args[0]);
  for (const verb of ["diff", "land", "retrace"]) expect(alone).not.toContain(verb);
});

test("the end of a text is what stands behind the checks, without a time", () => {
  const checks = "parse   ok       1 file\n  cells\n    FAIL    test     mends_nothing   example\n";
  const end = "test    failure  seed 0; 20 runs a property\n17 checks: 2 passed, 15 failed, 0 blocked";
  expect(theEnd(`${checks}mends\n  cells.placed\n${end} in 0.08s\n`)).toBe(`mends\n  cells.placed\n${end}\n`);
  expect(theEnd(`${checks}${end} in 12.40s, 1 warning\n`)).toBe(`${end}, 1 warning\n`);
  expect(theEnd("parse   failed   1 error\n")).toBe("parse   failed   1 error\n");
});

test("a log calls each rule whose arguments are easily made, and no other", () => {
  const rule = (name: string, form: string) => ({ decl: `m.${name}`, kind: "rule", form: `${name}${form}` });
  const log = calls([
    rule("fill", "(by: 2..=40, who: Text, twice: Bool = false) -> Int"),
    rule("drain", "()"),
    rule("book", "(on: Date)"),
    rule("all", "(of: Map[Text, Int])"),
    { decl: "m.f", kind: "fn", form: "f(n: Int) -> Int" },
  ]);
  const lines = (log ?? "")
    .trimEnd()
    .split("\n")
    .map((line) => JSON.parse(line));
  expect(lines.map((l) => l.rule)).toEqual(["m.fill", "m.drain", "m.fill", "m.drain", "m.fill", "m.drain"]);
  expect(lines[2]).toEqual({ rule: "m.fill", args: { by: 2, who: "a" }, ok: null, at: "3000000" });
  expect(calls([rule("book", "(on: Date)")])).toBeUndefined();
});
