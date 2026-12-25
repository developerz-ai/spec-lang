import { expect, test } from "bun:test";
import { golden, parting, shard } from "./same.ts";
import { asked, changed, questions } from "./verbs.ts";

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
  const all = questions("p", decls, ["how"], undefined).map((q) => q.args.join(" "));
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
  const all = questions("p", [{ decl: "m.f", kind: "fn" }], [], "tmp/p");
  const verbs = (leftOut: string[]) => asked("p", all, { p: leftOut }).map((q) => q.args.join(" "));
  expect(asked("other", all, { p: ["ask"] })).toEqual(all);
  expect(all.length - verbs(["ask", "test --mutate", "diff"]).length).toBe(3);
  expect(verbs(["test --mutate"]).filter((q) => q.startsWith("test")).length).toBe(2);
  expect(() => verbs(["asks"])).toThrow("which nobody asks");
});
