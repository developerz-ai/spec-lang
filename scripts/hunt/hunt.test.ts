import { describe, expect, it } from "bun:test";
import { inOtherOrder, renamer } from "./change.ts";
import { mended } from "./mend.ts";
import { filesOf, parted } from "./modules.ts";
import { program } from "./program.ts";
import { Rng } from "./rng.ts";
import { shrink } from "./shrink.ts";
import { mutant, shortened } from "./texts.ts";
import { at, list, type Node, put, render, type Value, walk } from "./tree.ts";
import { INT, listOf } from "./types.ts";

const int = (of: Node): Value => ({ ty: INT.name, least: "0", of });
const ints = (...items: Node[]): Value => ({ ty: listOf(INT).name, least: "[]", of: ["[", list("item", ", ", items), "]"] });

describe("a generated program", () => {
  it("is the same for the same seed and number", () => {
    expect(render(program(3, 7))).toBe(render(program(3, 7)));
    expect(render(program(3, 7))).not.toBe(render(program(3, 8)));
    expect(render(program(3, 7))).not.toBe(render(program(4, 7)));
  });

  it("has checks and types in nearly every one", () => {
    const texts = Array.from({ length: 20 }, (_, i) => render(program(1, i)));
    expect(texts.filter((t) => /^test /m.test(t) && /^type /m.test(t)).length).toBeGreaterThan(15);
  });
});

describe("the tree", () => {
  it("finds each node by its path and puts another one there", () => {
    const root = [ints(int("1"), int("2")), ";"];
    for (const { node, path } of walk(root)) expect(at(root, path)).toBe(node);
    const two = [...walk(root)].find(({ node }) => render(node) === "2");
    expect(render(put(root, two?.path ?? [], int("30")))).toBe("[1, 30];");
  });
});

describe("the shrinker", () => {
  const holding = (word: string) => async (some: Node[]) => some.map((n) => render(n).includes(word));

  it("cuts to the smallest program that shows the same, a value to a part of itself", async () => {
    const wrapped = int(["f(", int(["g(", int("77"), ") + ", int("5")]), ")"]);
    const root = list("declaration", "\n", [
      ["const a = ", int("4")],
      ["const b = ", ints(int("1"), wrapped, int("2"))],
    ]);
    expect(render(await shrink(root, holding("77"), 3))).toBe("const b = [77]");
  });

  it("keeps what a list has to have", async () => {
    expect(render(await shrink(list("row", ",", [int("8"), int("9")], 1), async (some) => some.map(() => true), 1))).toBe("0");
  });

  it("gives the program back when no smaller one shows it", async () => {
    expect(render(await shrink([int("12")], async (some) => some.map(() => false), 4))).toBe("12");
  });
});

describe("a program that is refused", () => {
  const error = (line: number, from: number, to: number) => ({
    code: "E-X",
    severity: "error" as const,
    message: "",
    span: { start: { line, col: from }, end: { line, col: to } },
  });
  // The first row has a character of two units, of which a column counts one.
  const root = list("declaration", "\n", ['const t = "😀";', ["const a = ", int("12"), ";"]]);

  it("loses the value that the error points at, then its declaration", () => {
    const at = error(2, 11, 13);
    const once = mended(root, [at], false);
    expect(render(once ?? "")).toBe('const t = "😀";\nconst a = 0;');
    expect(render(mended(once ?? "", [error(2, 11, 12)], false) ?? "")).toBe('const t = "😀";');
  });

  it("is given up when nothing is left to cut", () => {
    expect(mended("const a = 1;", [error(1, 1, 5)], false)).toBeUndefined();
  });
});

describe("other names", () => {
  it("are one for one, the same in every text, and leave words and escapes alone", () => {
    const rename = renamer(1);
    const text = rename('type S1 = V2(f3: u8, f4: i64); fn f3(v5: S1) = "\\u{1F600} v5"; // V2');
    const names = /^type (\w+) = (\w+)\((\w+): u8, (\w+): i64\); fn (\w+)\((\w+): (\w+)\) = "\\u\{1F600\} \6"; \/\/ \2$/.exec(text);
    expect(names).not.toBeNull();
    const [, type, variant, field, other, fn, param, again] = names ?? [];
    expect([fn, again]).toEqual([field, type]);
    expect(new Set([type, variant, field, other, param]).size).toBe(5);
    expect(rename("f3")).toBe(field ?? "");
  });

  it("leave alone what is none", () => {
    const rename = renamer(1, (name) => name === "f3");
    expect(rename('f3 = " 0 b3 V4"')).toEndWith(' = " 0 b3 V4"');
    expect(renamer(1)('url"http://a.b/?r=%C3%A9"')).toBe('url"http://a.b/?r=%C3%A9"');
  });
});

describe("a text that is nearly a program", () => {
  it("is the same for the same seed", () => {
    const from = ["fn f(x: Int) -> Int = x + 1;", "test t = { assert true; }"];
    const texts = Array.from({ length: 30 }, (_, i) => mutant(new Rng(2, i), from));
    expect(texts).toEqual(Array.from({ length: 30 }, (_, i) => mutant(new Rng(2, i), from)));
    expect(new Set(texts.map((t) => Buffer.from(t).toString("hex"))).size).toBeGreaterThan(20);
  });

  it("is cut down to the tokens that matter", async () => {
    const holds = async (some: Uint8Array) => /\(.*\).*@/s.test(new TextDecoder().decode(some));
    const left = await shortened(new TextEncoder().encode("fn f(x: Int) = 1;\n@note test t = { }"), holds);
    expect(new TextDecoder().decode(left)).toBe("()@");
  });
});

describe("a program in two modules", () => {
  const decls = [
    "type S1 = V2(c3: S1) | V4;",
    "fn f5(n6: S1) -> S1 = V2(c3: n6);",
    "state s7: S1 = V4;",
    "fn f8() -> S1 = s7;",
    "fn f9() -> S1 = f8();",
    'rule r10() -> Text = "V4 {f5(f9())}";',
  ];

  it("has what needs no state in one of its own, and names it from the other", () => {
    expect(filesOf(parted(decls))).toEqual([
      ["base.slg", "pub type S1 = V2(c3: S1) | V4;\npub fn f5(n6: S1) -> S1 = V2(c3: n6);\n"],
      [
        "m.slg",
        [
          "use base;",
          "state s7: base.S1 = base.V4;",
          "fn f8() -> base.S1 = s7;",
          "fn f9() -> base.S1 = f8();",
          'rule r10() -> Text = "V4 {base.f5(f9())}";',
        ].join("\n"),
      ],
    ]);
  });

  it("keeps a handler and whoever asks it together, and an address as it is", () => {
    const outside = [
      "type C3 = Int;",
      "handler h1 {\nfn ask0(n2: C3) -> C3;\n}",
      "fn f4() -> C3 = h1.ask0(3);",
      'const a5: Url = url"http://a.b/%C3";',
    ];
    expect(filesOf(parted(outside))).toEqual([
      ["base.slg", 'pub type C3 = Int;\npub const a5: Url = url"http://a.b/%C3";\n'],
      ["m.slg", "use base;\nhandler h1 {\nfn ask0(n2: base.C3) -> base.C3;\n}\nfn f4() -> base.C3 = h1.ask0(3);"],
    ]);
  });

  it("has a layout in the one and the `use` of its kind in both", () => {
    const stored = ["use storage.layout;", "@size(1B)\nlayout L1(c2: u8);", "state s3: L1 = L1(0u8);"];
    expect(filesOf(parted(stored))).toEqual([
      ["base.slg", "use storage.layout;\n@size(1B)\npub layout L1(c2: u8);\n"],
      ["m.slg", "use base;\nuse storage.layout;\nstate s3: base.L1 = base.L1(0u8);"],
    ]);
    expect(inOtherOrder(stored)).toEqual(["use storage.layout;", ...stored.slice(1).toReversed()]);
  });

  it("is one module when everything needs the state", () => {
    expect(filesOf(parted(["state s1: Int = 0;", "fn f2() -> Int = s1;"]))).toEqual([
      ["m.slg", "state s1: Int = 0;\nfn f2() -> Int = s1;"],
    ]);
  });
});
