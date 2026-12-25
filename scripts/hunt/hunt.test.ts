import { describe, expect, it } from "bun:test";
import { fewNames, renamed, without } from "./again.ts";
import { changed, inOtherOrder, renamer } from "./change.ts";
import { mended } from "./mend.ts";
import { filesOf, parted } from "./modules.ts";
import { program } from "./program.ts";
import { Rng } from "./rng.ts";
import { shrink } from "./shrink.ts";
import { inWords, Tally } from "./tally.ts";
import { mutant, shortened } from "./texts.ts";
import { at, list, type Node, put, render, type Value, walk } from "./tree.ts";
import { INT, listOf } from "./types.ts";
import { met } from "./verbs.ts";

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

describe("a change that is noticed", () => {
  // The engine says what the world is once, and refuses every program after it.
  const found = { check: "m.t1", status: "fail", diagnostic: 0 };
  const reply = { ok: false, result: { stage: "test", checks: [found] }, diagnostics: [{ code: "F-TEST", found: '"1"' }] };
  const sides = {
    written: (_: string, ask: (path: string) => Promise<unknown>) => ask("m.slg"),
    run: async () => ({ code: 1, out: JSON.stringify(reply), err: "" }),
    engine: async () => ({ refused: [{ message: "no" }] }),
  } as never;
  const root = list("decl", "\n", ["state told: List[Text];", "test t1 = {\n}"]);

  it("is asked for again by its name, whatever stands in that", async () => {
    const lets = "with a `let` for each result";
    const finding = await changed(sides, root, 1, lets);
    expect(finding?.change).toBe(lets);
    expect(finding?.kind).toStartWith("with a `..` for each result");
    expect((await changed(sides, root, 1))?.change).toBe("with its values written into it");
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

describe("names that are used again", () => {
  const root = list("decl", "\n", ["type P1(c2: Int);", "fn f3(n4: Int) -> Int = {\nlet v5 = n4;\nreturn v5 + n4;\n}"]);

  it("are those of the locals", () => {
    const names = fewNames(program(1, 1), new Rng(1));
    expect(names.size).toBeGreaterThan(9);
    expect(new Set(names.values()).size).toBeLessThan(9);
    expect([...names.keys()].every((n) => /^[vmwhypgni]\d+$/.test(n))).toBe(true);
  });

  it("are given back where the checker says something about them", () => {
    const names = new Map([
      ["n4", "a"],
      ["v5", "a"],
    ]);
    expect(render(renamed(root, names))).toContain("fn f3(a: Int) -> Int = {\nlet a = a;");
    const at = { code: "E-NAME-SHADOW", span: { start: { line: 3, col: 5 }, end: { line: 3, col: 6 } } } as never;
    const left = without(root, names, [at]);
    expect([...(left ?? [])]).toEqual([["n4", "a"]]);
    expect(without(root, left ?? new Map(), [at])).toBeUndefined();
  });
});

describe("what is lent, kept and laid out", () => {
  const texts = Array.from({ length: 150 }, (_, i) => render(program(9, i)));
  it.each([
    ["a place that a rule writes", /^rule r\d+\(n\d+: mut /m],
    ["a call that lends one", /\(mut [\w.[\]"]+[,)]/],
    ["a local function that writes a state", /^let v\d+ = h\d+ => \{\n.*s\d+/m],
    ["a layout that says its own size", /^layout L\d+\(c\d+: u\d+, c\d+: Bytes\[c\d+\]\);/m],
    ["a write that only one call in many meets, and that call", /^test [lr]\d+_met = \{\nlet g\d+ = s\d+;\nlet g\d+ = try_call\(r\d+\(/m],
    ["a function with a contract that is called often", /^for i\d+ in 0\.\.<1[2-6] \{\nk\d+\(/m],
  ])("has %s", (_, form) => {
    expect(texts.some((t) => form.test(t))).toBe(true);
  });
});

describe("how much a hunt stands for", () => {
  it("is counted by programs that got an answer, each once", () => {
    const tally = new Tally();
    for (const program of [1, 2, 3]) tally.asked("engine", program);
    // Asked again with other names, it is still one program, and one answer is enough.
    tally.asked("engine", 3, true);
    tally.asked("prove", 2, true);
    tally.asked("prove", 3);
    tally.wrote(2, true);
    tally.wrote(3, false);
    expect(tally.counts()).toEqual({
      engine: { asked: 3, silent: 0, rare: 2, met: 1 },
      prove: { asked: 2, silent: 1, rare: 1, met: 0 },
    });
    expect(inWords(tally.counts())).toBe(
      "engine 3, 2 with a rare write, 1 of them against a claim; prove 2 (1 without an answer), 1 with a rare write, 0 of them against a claim",
    );
  });

  it("knows a claim that the call made for it breaks from one of what the rule calls", () => {
    const answer = (code: string, of: string) => ({
      checks: new Map([["m.r1_met", { status: "fail", code }]]) as never,
      blamed: new Map([["m.r1_met", of]]),
    });
    expect(met(answer("E-CLAIM-POST", "m.r1"))).toBe(true);
    expect(met(answer("E-CLAIM-POST", "m.f2"))).toBe(false);
    expect(met(answer("F-TEST", "m.r1_met"))).toBe(true);
    expect(met({ checks: new Map() })).toBeUndefined();
  });
});
