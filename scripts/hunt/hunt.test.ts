import { describe, expect, it, spyOn } from "bun:test";
import { chmodSync, existsSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fewNames, renamed, without } from "./again.ts";
import { changed, inOtherOrder, lookingOther, renamer, withLets } from "./change.ts";
import { Forms, meetings } from "./forms.ts";
import { logOf, storeOf } from "./log.ts";
import { HEAD, mended } from "./mend.ts";
import { filesOf, parted } from "./modules.ts";
import { program } from "./program.ts";
import { Rng } from "./rng.ts";
import { shrink } from "./shrink.ts";
import { SILENT, Sides, whyOf } from "./sides.ts";
import { isNamedTwice, isTold, landedOf, partsOf } from "./steps/away.ts";
import { both } from "./steps/both.ts";
import { declsOf, drawn, type Step, untidy } from "./steps/draw.ts";
import { another, play } from "./steps/play.ts";
import { byKind, fewer } from "./steps/run.ts";
import { Editor, Late } from "./steps/ways.ts";
import { counted, inWords, leastOf, type Partly, quiet, Tally } from "./tally.ts";
import { mutant, shortened } from "./texts.ts";
import { at, isList, list, type Node, put, render, type Value, walk } from "./tree.ts";
import { INT, listOf } from "./types.ts";
import { isUntold, met, promised, proofs, provingOf } from "./verbs.ts";

/** A toolchain that does this, whatever it is asked. */
function answering(script: string): { dir: string; checker: string } {
  const dir = mkdtempSync(join(tmpdir(), "hunt-"));
  const checker = join(dir, "spec-lang");
  writeFileSync(checker, `#!/bin/sh\n${script}\n`);
  chmodSync(checker, 0o755);
  return { dir, checker };
}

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

  it("has the text of a value and not the value", () => {
    for (let i = 0; i < 100; i++) expect(render(program(2, i))).not.toContain("[object");
  });

  it("has each of the forms that few programs have, in one of six hundred", () => {
    const all = Array.from({ length: 600 }, (_, i) => render(program(5, i))).join("\n");
    const words = ["Bool", "u8", "i8", "u16", "i16", "u32", "i32", "u64", "i64"].map((w) => `Atomic[${w}]`);
    const forms = {
      "one in a record in a map": /^s\d+\[n\d+\]\.c\d+\.store\(/m,
      "what it is given may fail": /\.fetch_add\(f\d+\(/,
      "a record without fields": /^type P\d+\(\)/m,
      "a layout without fields": /^layout L\d+\(\)/m,
      "a layout that counts items": /^layout L\d+\(.*Array\[\w+, c\d+\]\);/m,
      "rows of tenants": /^@tenant\(/m,
      "rows that a state guards": /^@access\(c\d+ -> all/m,
      "a flow that says who": /^@edge\(.* by: f\d+\)/m,
      "what only a backend has": / = foreign c "/,
      "a task in a task": /^task j\d+\([\s\S]*?^(?:let v\d+ = )?\(?j\d+\(/m,
      "an error of another module": /Held\(4\)/,
      "a task that listens": /^@on\(e\d+\)\n(?:@.*\n)*task /m,
      "a default that calls": /^(?:fn|rule|task) \w+\(.*n\d+: \w+ = f\d+\(/m,
    };
    expect(words.filter((w) => !all.includes(w))).toEqual([]);
    expect(Object.entries(forms).flatMap(([what, form]) => (form.test(all) ? [] : [what]))).toEqual([]);
  }, 60_000);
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

  it("says what it uses and how it fails where it has to, as the checker offers it", () => {
    const rule = list("declaration", "\n", ["state n: Int;", [list(HEAD, "", [["pub "]]), "rule r() = { n = ", int("1"), "; }"]]);
    const missing = (code: string, line: number, expected: string) => ({ ...error(line, 10, 11), code, expected });
    const uses = mended(rule, [missing("E-EFFECT-UNDECLARED", 2, "@uses(n.read)")], false);
    expect(render(uses ?? "")).toBe("state n: Int;\n@uses(n.read)\npub rule r() = { n = 1; }");
    const more = [missing("E-EFFECT-UNDECLARED", 3, "@uses(n.write)"), missing("E-FAIL-UNDECLARED", 3, "@fails(Odd)")];
    const both = more.reduce<Node | undefined>((n, e) => n && mended(n, [e], false), uses);
    expect(render(both ?? "")).toBe("state n: Int;\n@fails(Odd)\n@uses(n.write)\npub rule r() = { n = 1; }");
    // One that the checker cannot offer as source is cut like any other mistake.
    expect(render(mended(rule, [missing("E-EFFECT-UNDECLARED", 2, "something else")], false) ?? "")).toBe("state n: Int;");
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

  it("are no words that the text has already", () => {
    const names = Array.from({ length: 200 }, (_, i) => `t${i}`).join(" ");
    expect(renamer(1)(names)).toMatch(/\bself\b/);
    expect(renamer(1)(`type C = Int where self != 0; ${names}`).match(/\bself\b/g)).toHaveLength(1);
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
    // Which of two listeners is first is what the text says, and no promise.
    const heard = ["event e1();", "@on(e1)\nrule r1() = {\n}", "@on(e1)\nrule r2() = {\n}"];
    expect(inOtherOrder(heard)).toEqual(heard);
    expect(inOtherOrder(heard.slice(1))).toEqual(heard.slice(1));
    expect(inOtherOrder(heard.slice(0, 2))).toEqual(heard.slice(0, 2).toReversed());
  });

  it("names an error with data by the module that has it", () => {
    const failing = ["type Held(by: Int);", "fn f1() -> Int = fail Held(3);", "state s2: Int = 0;", "rule r3() = {\nfail Held(s2);\n}"];
    expect(filesOf(parted(failing))).toEqual([
      ["base.slg", "pub type Held(by: Int);\npub fn f1() -> Int = fail Held(3);\n"],
      ["m.slg", "use base;\nstate s2: Int = 0;\nrule r3() = {\nfail base.Held(s2);\n}"],
    ]);
  });

  it("leaves as it is what others may call already", () => {
    const open = ["type Held(by: Int);", "@fails(Held)\npub fn f1() -> Int = fail Held(3);", "@fails(Held)\npub rule r2() -> Int = f1();"];
    expect(filesOf(parted(open))).toEqual([
      ["base.slg", "pub type Held(by: Int);\n@fails(Held)\npub fn f1() -> Int = fail Held(3);\n"],
      ["m.slg", "use base;\n@fails(base.Held)\npub rule r2() -> Int = base.f1();"],
    ]);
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
    ["rows of tenants, and a flow that says who moves them", /^@tenant\([\s\S]*^@edge\(V\d+ -> V\d+, via: r\d+, by: f\d+\)/m],
    ["a state that says whose its rows are", /^@access\(c\d+ -> all, f\d+ -> /m],
    ["a write behind a rare condition to a row of somebody", /^@access\(true\)\nrule r\d+\(by: .*\{\nif n\d+ \* \d \+ /m],
    ["a place read and written in one step", /= machine \{\n[\s\S]*\.(?:fetch_add|replace_if)\(/],
    ["a body that only a backend has", /= foreign c "lib#[fr]\d+";/],
    ["a task that calls a task", /^task j\d+[^}]*\bj\d+\(/m],
    ["a function with a contract that is called often", /^for i\d+ in 0\.\.<1[2-6] \{\nk\d+\(/m],
  ])("has %s", (_, form) => {
    expect(texts.some((t) => form.test(t))).toBe(true);
  });
});

describe("the forms that meet", () => {
  const rows = "type C1 = Map[1..=4, P2] where self.size >= 1;";
  const held = "@access(c3 -> all)\nstate s4: C1 = Map(1 -> P2(V5));";
  const drawn = (...decls: string[]): string => {
    const forms = new Forms();
    forms.drawn(1, decls);
    return forms.inWords(new Set([1]));
  };
  const of = (table: string, form: string): string[] => table.split("\n").slice(table.split("\n").findIndex((l) => l.startsWith(form)));

  it("are those of one declaration, and of one that names the other", () => {
    expect(meetings([rows, held]).size).toBeGreaterThan(meetings([rows]).size + meetings([held]).size);
    const [head, met, never] = of(drawn(rows, held), "`@access` of a state");
    expect(head).toBe("`@access` of a state: 1/1");
    expect(met).toContain("a `where` about a whole collection 1/1");
    expect(never).toContain("`@post`");
  });

  it("are none where two stand in one program and neither names the other", () => {
    const [, , never] = of(drawn(rows, held.replace("C1", "Map[1..=4, P2]")), "`@access` of a state");
    expect(never).toContain("a `where` about a whole collection");
  });

  it("are for rows that a state guards what the rest of a program is made of", () => {
    const forms = new Forms();
    for (let i = 0; i < 300; i++) {
      const tree = program(5, i);
      if (isList(tree)) forms.drawn(i, tree.items.map(render));
    }
    const [, met = ""] = of(forms.inWords(new Set()), "`@access` of a state");
    for (const other of ["a `where` about a whole collection", "`@post`", "`@guard`", "a parameter that is lent", "a law of a run"])
      expect(met).toContain(`${other} `);
  }, 60_000);
});

describe("the log of a run", () => {
  const decls = [
    "type P1(@pii c2: Int, c3: Option[Option[Int]]);",
    "type S4 = V5 | V6(c7: Time, c8: Money[USD]);",
    "rule r9(n10: P1, n11: S4) -> (Bool, Map[Int, Text]) = {\n}",
    "rule k12() = {\n}",
  ];
  const did = (ran: string, answer: string) => logOf(decls, [{ ran, answer }])?.[0];

  it("has arguments and answers as a store has them", () => {
    expect(did("let g1 = try_call(r9(P1(-3, c3: Some(none)), n11: V6(2min, c8: 1.50USD)))", 'Ok((true, Map(1 -> "a\\u{1}\\"")))')).toBe(
      '{"rule":"m.r9","args":{"n10":{"c2":-3,"c3":{"some":null}},"n11":{"V6":{"c7":"120000000000","c8":"1.50USD"}}},"ok":[true,[[1,"a\\u0001\\""]]]}',
    );
    expect(did("let g1 = try_call(r9(P1(1, c3: Some(Some((2)))), n11: V5))", "Err(fail Held(3))")).toBe(
      '{"rule":"m.r9","args":{"n10":{"c2":1,"c3":{"some":2}},"n11":"V5"},"fails":"Held"}',
    );
    expect(did("k12()", "")).toBe('{"rule":"m.k12","args":{},"ok":null}');
  });

  it("begins with the store of an app that nobody has used, unless a value has no place in one", () => {
    const store = (...answers: string[]) =>
      storeOf(
        decls,
        ["s1", "told"],
        answers.map((answer) => ({ answer })),
      );
    expect(store("Map(1 -> P1(-3, c3: none))", '["a"]')).toBe('{"world":{"version":1,"s1":[[1,{"c2":-3,"c3":null}]],"told":["a"]}}');
    expect(store('b"a"', "[]")).toBeUndefined();
  });

  it("is none where a statement is no call, or a value has no place in a store", () => {
    expect(did("tasks.drain()", "")).toBeUndefined();
    expect(did("let g1 = try_call(r9(P1(9007199254740993, c3: none), n11: V5))", "Err(fail Odd)")).toBeUndefined();
    expect(did('let g1 = try_call(r9(P1(1, c3: b"a"), n11: V5))', "Err(fail Odd)")).toBeUndefined();
  });
});

describe("a program that only looks another", () => {
  it("has a name for each result but one that holds functions", () => {
    const [plain, holds] = ["fn f1(n2: Int) -> Int = {\nreturn n2;\n}", "fn f3() -> List[(Int -> Int)] = {\nreturn [h4 => h4];\n}"];
    expect(withLets(`${plain}\n${holds}\n${plain}`)).toBe(
      [plain, holds, plain].map((d) => (d === plain ? d.replace("return n2;", "let given = n2;\nreturn given;") : d)).join("\n"),
    );
  });

  it("may be one that nobody can compare, and is weaker all the same for one thing besides", () => {
    const gap = "not compared: stops: E-RUNTIME: too deep";
    for (const why of ["on it hangs `m.t1`", "it is `pub`: others may hang on it", "it is a check"])
      expect(isUntold({ what: ["it leans on m.f", gap, why] })).toBe(true);
    expect(isUntold({ what: [gap, "on it hangs `m.r1`", "what is refused by `m.r1` is another thing with it"] })).toBe(false);
    expect(isUntold({ what: [gap, "`f` comes to `foreign` and only a backend runs it"] })).toBe(true);
    expect(isUntold({ what: [gap, "`@guard(n > 1 else No)` is gone"] })).toBe(false);
    expect(isUntold({ what: ["it leans on m.f", gap], passesNow: [{ asks: "f(1)" }] })).toBe(false);
    expect(isUntold({ what: ["it leans on m.f"] })).toBe(false);
  });

  it("has a name for each result of a rule, and its tests as they were", () => {
    const text = lookingOther(["rule r1() -> Int = {\nreturn 1;\n}", "test t2(n3: Int) -> Bool = {\nreturn true;\n}"]);
    expect(text).toContain("rule r1() -> Int = {\nlet given = 1;\nreturn given;\n}");
    expect(text).toContain("test t2(n3: Int) -> Bool = {\nreturn true;\n}");
  });
});

describe("a law that the checker has promised", () => {
  it("is a finding when a run breaks it, and none when the run stops for something else", () => {
    const answer = (code: string) => ({ checks: new Map([["m.l1_holds", { status: "fail", code }]]) as never });
    expect(promised(answer("F-LAW"))?.said).toBe("m.l1_holds");
    expect(promised(answer("E-CLAIM"))).toBeUndefined();
  });
});

describe("a proof that a run breaks", () => {
  it("is a finding when `prove` says so itself", async () => {
    const reply = { result: { declarations: [] }, diagnostics: [{ code: "E-PROVE-UNSOUND", message: "a run breaks it" }] };
    const sides = { run: async () => ({ code: 1, out: JSON.stringify(reply), err: "" }) } as never;
    const tell = { levels: () => undefined, partly: () => undefined };
    expect(await proofs(sides, "m.slg", provingOf(0), { checks: new Map() }, tell)).toMatchObject({ kind: "says E-PROVE-UNSOUND" });
  });

  it("is looked for at each budget, with `--self-check` and without", () => {
    expect(new Set(Array.from({ length: 12 }, (_, i) => provingOf(i).join(" "))).size).toBe(6);
  });

  it("is held against the claim that the call is about, and not against another of the same `fn`", async () => {
    const told: Partly[] = [];
    const levels: string[] = [];
    const claims = [
      { claim: "m.f1[Int]#add", kind: "fits", level: "proven" },
      { claim: "m.f1[Int]#post", kind: "post", level: "unknown" },
    ];
    const reply = { result: { declarations: [{ name: "m.f1[Int]", claims }] }, diagnostics: [] };
    const sides = { run: async () => ({ code: 0, out: JSON.stringify(reply), err: "" }) } as never;
    const answer = { checks: new Map([["m.f1_part", { status: "fail", code: "E-CLAIM-POST" }]]) as never };
    const tell = {
      levels: (all: string[]) => void levels.push(...all),
      partly: (all: Partly[]) => void told.push(...all),
    };
    expect(await proofs(sides, "m.slg", provingOf(0), answer, tell)).toBeUndefined();
    expect(told).toEqual([{ claim: "m.f1[Int]#post", isProven: false, isBroken: true }]);
    expect(levels).toEqual(["proven", "unknown"]);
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

  it("says how many claims over a part of the rows are proven, and how many cannot be", () => {
    const tally = new Tally();
    const claim = (isProven: boolean, isBroken: boolean) => ({ claim: "m.f1#post", isProven, isBroken });
    tally.partly(1, [claim(true, false), claim(false, true)]);
    tally.partly(2, [claim(false, false)]);
    tally.partly(3, []);
    expect(tally.ofRows()).toEqual({ programs: 2, claims: 3, broken: 1, proven: 1 });
    tally.said(1, ["proven", "unknown"]);
    tally.said(2, ["proven"]);
    expect(tally.ofClaims()).toEqual({ programs: 2, claims: 3, levels: { proven: 2, unknown: 1 } });
  });

  const run = { without: [], targets: ["rust"], texts: 5, isOne: false };

  it("needs an answer of each side that is named", () => {
    expect(leastOf(run, [])).toEqual({ engine: 1, lir: 1, prove: 1, rust: 1, texts: 1 });
    expect(leastOf({ ...run, without: ["prove", "lir"], targets: [], texts: 0 }, [])).toEqual({ engine: 1 });
    // One program of four is for `prove`.
    expect(leastOf({ ...run, targets: [], texts: 0, isOne: true }, [])).toEqual({ engine: 1, lir: 1 });
    expect(leastOf(run, ["engine=2400", "rust=125"])).toEqual({ engine: 2400, lir: 1, prove: 1, rust: 125, texts: 1 });
  });

  it("takes no number for a side that is not asked, and nothing that is no number", () => {
    for (const wrong of ["cpp=3", "toString=1", "engine", "engine=0", "engine=many", "=3"]) expect(leastOf(run, [wrong])).toBeUndefined();
    expect(leastOf({ ...run, without: ["prove"] }, ["prove=3"])).toBeUndefined();
  });

  it("is nothing where nobody was asked, or nobody answered", () => {
    const answered = { asked: 9, silent: 0 };
    const all = { engine: answered, lir: answered, prove: answered, rust: answered, texts: answered };
    const least = leastOf(run, []) ?? {};
    expect(quiet(all, least)).toEqual([]);
    for (const side of ["engine", "lir", "prove", "rust", "texts"]) {
      const { [side as "lir"]: _, ...others } = all;
      expect(quiet(others, least)).toEqual([`${side} was asked 0 times and answered 0, at least 1 are needed`]);
      expect(quiet({ ...all, [side]: { asked: 9, silent: 9 } }, least)).toHaveLength(1);
      expect(quiet({ ...all, [side]: { asked: 9, silent: 8 } }, least)).toEqual([]);
    }
    expect(quiet(all, { engine: 10, lir: 9 })).toEqual(["engine was asked 9 times and answered 9, at least 10 are needed"]);
  });

  it("ends a run red whose checker takes no program", () => {
    const refused = { ok: false, result: { stage: "check" }, diagnostics: [{ severity: "error", code: "E-NONE", message: "no" }] };
    const { dir, checker } = answering(`echo '${JSON.stringify(refused)}'\nexit 1`);
    const hunt = (...args: string[]) => {
      const env = { ...process.env, SPEC_LANG: checker };
      const ran = Bun.spawnSync([process.execPath, join(import.meta.dir, "run.ts"), "--programs", "2", ...args], { env });
      return { code: ran.exitCode, said: ran.stderr.toString().trim().split("\n") };
    };
    const none = (side: string) => `says too little: ${side} was asked 0 times and answered 0, at least 1 are needed`;
    try {
      expect(hunt("--target", "rust")).toEqual({ code: 1, said: ["engine", "lir", "prove", "rust"].map(none) });
      // Texts are not asked beside one program.
      expect(hunt("--only", "0", "--texts", "5", "--without", "lir")).toEqual({ code: 1, said: ["engine", "texts"].map(none) });
      expect(hunt("--least", "rust=5").code).toBe(2);
    } finally {
      rmSync(dir, { recursive: true });
    }
  });

  it("asks for a number that asks something, in the hunts of steps and of tries too", () => {
    const { dir, checker } = answering("exit 1");
    const ends = (hunt: string, ...args: string[]) => {
      const env = { ...process.env, SPEC_LANG: checker };
      return Bun.spawnSync([process.execPath, join(import.meta.dir, hunt, "run.ts"), ...args], { env }).exitCode;
    };
    try {
      for (const hunt of ["steps", "tries"])
        for (const none of [
          ["--jobs", "0"],
          ["--programs", "0"],
          ["--programs", "x"],
          ["--seed", "1.5"],
          ["--seed", "9007199254740993"],
          // So many nines are `Infinity`, which is no length of a list.
          ["--programs", "9".repeat(400)],
          ["--jobs", "5000000000"],
        ])
          expect([none, ends(hunt, ...none)]).toEqual([none, 2]);
      expect(ends("steps", "--steps", "0")).toBe(2);
      // No program is one for this checker, so no sequence begins.
      expect(ends("steps", "--programs", "2")).toBe(1);
    } finally {
      rmSync(dir, { recursive: true });
    }
  });

  it("finds by long traces what is cut down by long traces", async () => {
    const check = (status: string) => ({ check: "m.one", status, digest: status });
    const of = (status: string) => JSON.stringify({ ok: true, result: { stage: "test", checks: [check(status)] }, diagnostics: [] });
    // Only of many steps the two sides part, and only with four checks at once the engine ends.
    const { dir, checker } = answering(
      `case "$*" in *"--jobs 4"*) echo no >&2; exit 101;; lir*400*) echo '${of("fail")}';; *) echo '${of("pass")}';; esac`,
    );
    const sides = new Sides(checker, dir, 1);
    try {
      const alone = new Map([["m.one", { status: "pass" as const, digest: "pass" }]]);
      const [long, jobs] = [await sides.long("m.slg"), await sides.atOnce("m.slg", alone)];
      expect([long, jobs].map((said) => (said === SILENT ? "silent" : said?.side))).toEqual(["long", "jobs"]);
    } finally {
      rmSync(dir, { recursive: true });
    }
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

  it("says why a target gave no answer, and how often", () => {
    const side = (outcome: "ran" | "unjudged", ...problems: string[]) => ({ name: "ts", problems, outcome });
    const refused = side("ran", "does not print", "error[E-UNSUPPORTED]: unsupported: a generated `Atomic`", "  --> m.slg:3:1");
    const late = side("unjudged", "not judged", "the clock ended it");
    expect(counted([late, refused, undefined, refused].map(whyOf))).toEqual([
      ["E-UNSUPPORTED: a generated `Atomic`", 2],
      ["not judged: the clock ended it", 1],
      ["the judge names no such program", 1],
    ]);
  });
});

describe("a sequence of edits", () => {
  const text = [
    "use b;",
    "",
    "// Of the shop.",
    '@why("fn no is no declaration here")',
    "@post(result >= 0)",
    "pub fn total(n: Int) -> Int = n;",
    "",
    "app.state cups: Int = 0;",
    "",
  ].join("\n");

  it("reads each declaration with its notes, and where its name stands", () => {
    const [total, cups, ...none] = declsOf("a/shop.slg", text);
    expect(none).toEqual([]);
    expect(total).toMatchObject({ module: "a.shop", kind: "fn", name: "total" });
    expect(total?.text).toStartWith("@why(");
    expect(text.slice(total?.nameAt)).toStartWith("total(");
    expect(cups).toMatchObject({ kind: "app.state", name: "cups", text: "app.state cups: Int = 0;\n" });
  });

  it("reads the members of a type and of a kind behind them, and no statement as one", () => {
    const type = 'type Seat(no: Int = 1) {\n  @why("w")\n  fn free(s: Seat) -> Bool = {\n    return s.no > 0;\n  }\n}\n\n';
    const kind =
      "kind kept {\n  pub type this(data);\n\n  state this: List[this];\n}\n\nfn last() -> Int = {\n  let a = 1;\n  return a;\n}\n";
    const lambda = "\nrule put(a: Int) = each(k => {\n  let b = k;\n  return b;\n});\n";
    const renamed = "\npub x14 X4(row: Int);\n";
    const all = declsOf("a.slg", type + kind + lambda + renamed);
    expect(all.map((d) => d.name)).toEqual(["Seat", "Seat.free", "kept", "kept.this", "kept.this#state", "last", "put", "X4"]);
    expect(all[1]?.text).toBe('  @why("w")\n  fn free(s: Seat) -> Bool = {\n    return s.no > 0;\n  }\n');
    expect(all[0]?.text).toBe(type);
  });

  it("knows a declaration that got two new names", () => {
    const [lock, pin] = [
      { op: "rename", target: "safe.lock", to: "x3" },
      { op: "rename", target: "safe.x3", at: "pin", to: "x4" },
    ];
    expect(isNamedTwice([[lock], [pin]])).toBe(true);
    expect(isNamedTwice([[pin], [lock]])).toBe(false);
    expect(isNamedTwice([[lock], [{ ...pin, target: "safe.open" }]])).toBe(false);
  });

  it("draws the same steps for the same seed, and every operation in some", () => {
    const files = new Map([["shop.slg", text]]);
    const steps = (seed: number) => Array.from({ length: 200 }, (_, i) => drawn(new Rng(seed, i), files, i));
    expect(steps(1)).toEqual(steps(1));
    expect(steps(1)).not.toEqual(steps(2));
    expect(new Set(steps(1).flatMap((s) => s.map((e) => e.op)))).toEqual(new Set(["rename", "move", "add", "replace", "remove", "create"]));
  });

  it("is told of the one that lost something, by its name or the one of before, and not of another", () => {
    const files = new Map([["till.slg", "rule x3(a: Int) = { x = a; }\n\nrule other(a: Int) = { x = a; }\n"]]);
    const steps = [[{ op: "rename", target: "main.take", to: "x3" }], [{ op: "move", target: "main.x3", to: "till" }]];
    const told = (decl: string, gone = false, of = { module: "till", name: "x3" }) => isTold([{ decl, gone, what: [] }], files, steps, of);
    expect([told("till.x3"), told("main.take", true)]).toEqual([true, true]);
    expect([told("till.other"), told("main.other", true), told("main.take", true, { module: "till", name: "other" })]).toEqual([
      false,
      false,
      false,
    ]);
    expect(isTold([], files, steps, { module: "till", name: "x3" })).toBe(false);
  });

  it("is told of each that a kind made, where the kind lost something", () => {
    const kind = (name: string, inside: string) => `kind ${name} {\n${inside}}\n\n`;
    const text = `${kind("kept", "  @guard(a > 0)\n  rule put(a: Int);\n")}${kind("shelf", "  kept cups;\n")}shelf top;\n\nkept jars;\n\nfn free() -> Int = 1;\n`;
    const told = (decl: string, name = "kept.put") => isTold([{ decl, what: [] }], new Map([["m.slg", text]]), [], { module: "m", name });
    expect(["m.jars", "m.jars.put", "m.top.cups.put", "m.kept.put"].map((decl) => told(decl))).toEqual([true, true, true, true]);
    expect([told("m.free"), told("m.jars", "free")]).toEqual([false, false]);
  });

  it("takes no answer of `land` for none, and not for something weaker", () => {
    const landed = { weaker: [{ decl: "m.f", what: ["it is gone"] }] };
    expect(landedOf({ code: 3, out: JSON.stringify({ result: landed }), err: "" })).toEqual(landed);
    const none = landedOf({ code: 101, out: "", err: "thread main panicked" });
    expect("kind" in none && [none.kind, none.said]).toEqual(["land ends with n and gives no reply", "thread main panicked"]);
  });

  it("that runs out of time before its first step is counted, and ends no other", () => {
    const { dir, checker } = answering('case "$1" in lir) kill -TERM $$;; esac');
    try {
      const run = [process.execPath, join(import.meta.dir, "steps/run.ts"), "--programs", "3"];
      const { exitCode, stdout } = Bun.spawnSync(run, { env: { ...process.env, SPEC_LANG: checker } });
      const late = /\n3 sequences ended at a time limit, which says nothing of them: (.*)\n/.exec(stdout.toString())?.[1];
      expect([exitCode, late?.split(", ").sort()]).toEqual([1, ["0 at `lir`", "1 at `lir`", "2 at `lir`"]]);
    } finally {
      rmSync(dir, { recursive: true });
    }
  });

  const said = (kind: string) => ({ side: "steps", kind, said: "" });
  const step = (target: string) => [{ op: "remove", target }];

  it("is cut down as far as the time goes", async () => {
    const all = ["a", "b", "c", "d"].map(step);
    const shows = (steps: Step[]) => steps.some(([e]) => e?.target === "c");
    const played = (steps: Step[]) => ({ steps, ...(shows(steps) ? { finding: said("it") } : {}) });
    // The last is the one after which it showed.
    expect(await fewer(all, "it", async (left) => played(left))).toEqual(["c", "d"].map(step));
    let times = 0;
    const late = async (left: Step[]) => {
      if (++times > 1) throw new Late("test");
      return played(left);
    };
    expect(await fewer(all, "it", late)).toEqual(["b", "c", "d"].map(step));
    const broken = async () => Promise.reject(new Error("no answer"));
    expect(await fewer(all, "it", broken).catch((e: Error) => e.message)).toBe("no answer");
  });

  it("that shows what another shows too is the first of the shortest, whichever ended first", () => {
    const found = (index: number, kind: string, n: number) => {
      return { index, name: "p", files: new Map(), steps: Array.from({ length: n }, () => step("a")), finding: said(kind) };
    };
    const all = [found(7, "x", 2), found(3, "y", 4), found(5, "x", 2), found(1, "x", 3)];
    const shown = (of: typeof all) => byKind(of).map(({ kind, those, least }) => [kind, those.map((f) => f.index), least.index]);
    expect(shown(all)).toEqual([
      ["x", [1, 5, 7], 5],
      ["y", [3], 3],
    ]);
    expect(shown(all.toReversed())).toEqual(shown(all));
  });

  it("goes on when one of three on a folder is late, only when nobody writes there any more", async () => {
    // Whoever tests is ended by the clock, and an edit goes on for a while.
    const { dir, checker } = answering(
      `case "$1" in test) kill -TERM $$;; edit) sleep 0.3; mkdir -p "$2"; echo late > "$2/late.slg"; echo '{"ok":true,"result":{"written":true},"diagnostics":[]}';; esac`,
    );
    const work = join(dir, "work");
    try {
      const env = { spec: checker, cache: join(dir, "cache") };
      const step = [{ op: "add" as const, target: "m", with: "const A: Int = 1;" }];
      const files = new Map([["m.slg", "const B: Int = 1;\n"]]);
      expect(await both(env, work, files, (_, i) => (i < 9 ? step : undefined), true).catch((e) => e instanceof Late)).toBe(true);
      await Bun.sleep(600);
      expect(existsSync(work)).toBe(false);
    } finally {
      rmSync(dir, { recursive: true });
    }
  });

  it("finds an edit that was said to be written and is not there, of the one who edits too", async () => {
    // Beside another it writes nothing of his, and by himself it does.
    const { dir, checker } = answering(
      `ok='{"ok":true,"result":{"written":true,"checks":{"red":[]}},"diagnostics":[]}'
[ "$1" = edit ] || { sleep 0.1; echo "$ok"; exit; }
said=$(cat)
case "$said" in *Side*) echo "$said" | sed 's/.*"with":"//; s/".*//' >> "$2/beside.slg";; esac
case "$2" in *-calm) echo 'const A: Int = 1;' >> "$2/m.slg";; esac
echo "$ok"`,
    );
    try {
      const step = [{ op: "add" as const, target: "m", with: "const A: Int = 1;" }];
      const files = new Map([["m.slg", "const B: Int = 1;\n"]]);
      const env = { spec: checker, cache: join(dir, "cache") };
      const { finding } = await both(env, join(dir, "work"), files, (_, i) => (i < 1 ? step : undefined), true);
      expect(finding?.kind).toBe("an edit that was written is lost");
      expect(finding?.said).toContain("m.slg");
      expect(readdirSync(dir).filter((name) => name.startsWith("work"))).toEqual([]);
    } finally {
      rmSync(dir, { recursive: true });
    }
  });

  it("leaves no server and no folder behind when one of them never begins", async () => {
    const { dir, checker } = answering(`echo $$ > "$(dirname "$0")/$1.pid"; exec sleep 60`);
    const pids = () =>
      ["lsp", "mcp"].map((way) => Number(existsSync(join(dir, `${way}.pid`)) && readFileSync(join(dir, `${way}.pid`), "utf8")));
    const begin = spyOn(Editor.prototype, "begin").mockImplementation(async () => {
      for (let i = 0; i < 400 && !pids().every(Boolean); i++) await Bun.sleep(5);
      throw new Late("initialize");
    });
    const lives = (pid: number): boolean => {
      try {
        return process.kill(pid, 0);
      } catch {
        return false;
      }
    };
    const work = join(dir, "work");
    try {
      const played = play({ spec: checker, cache: join(dir, "cache") }, work, new Map(), () => undefined, new Rng(1));
      expect(await played.catch((e) => e instanceof Late)).toBe(true);
      for (let i = 0; i < 400 && pids().some(lives); i++) await Bun.sleep(5);
      expect([existsSync(work), pids().map(Boolean), pids().filter(lives)]).toEqual([false, [true, true], []]);
    } finally {
      begin.mockRestore();
      rmSync(dir, { recursive: true });
    }
  });

  it("takes an editor's rename without an edit for a refusal", async () => {
    const server = `for await (const bytes of Bun.stdin.stream()) for (const [, id] of Buffer.from(bytes).toString().matchAll(/"id":(\\d+)/g)) {
  const text = JSON.stringify({ jsonrpc: "2.0", id: Number(id), result: null });
  await Bun.write(Bun.stdout, "Content-Length: " + text.length + "\\r\\n\\r\\n" + text);
}`;
    const { dir, checker } = answering(`exec ${process.execPath} -e '${server}'`);
    writeFileSync(join(dir, "m.slg"), "const A: Int = 1;\n");
    const editor = new Editor({ spec: checker, cache: join(dir, "cache") }, dir);
    try {
      await editor.begin();
      expect(await editor.make([{ op: "rename", target: "m.A", to: "B" }])).toMatchObject({ wrote: false });
    } finally {
      editor.end();
      rmSync(dir, { recursive: true });
    }
  });

  it("takes away a clause, a claim or a check, and leaves the rest as it stands", () => {
    const rule = '@why("it (is) so")\n@guard(\n  a > 0 else Bad(")"),\n)\n@post(a > 0)\npub rule go(a: Int) = { x = a; }\n\n';
    const type = "type Row(a: Small) where self.a > 0 {\n  @pre(b > 0)\n  fn of(b: Int) -> Int = b;\n}\n\n";
    const all = declsOf("a.slg", `${rule}${type}type Small = Int where self >= 0;\n\ntest none = { assert 1 == 1; }\n`);
    const gone = Object.fromEntries(all.map((d) => [d.name, partsOf(d).map((p) => p.gone)]));
    expect(gone).toEqual({
      go: ['@guard(\n  a > 0 else Bad(")"),\n)\n', "@post(a > 0)\n"],
      Row: [" where self.a > 0"],
      "Row.of": ["  @pre(b > 0)\n"],
      Small: [" where self >= 0"],
      none: ["test none = { assert 1 == 1; }\n"],
    });
    expect(partsOf(all[0] as (typeof all)[0])[0]?.left).toBe('@why("it (is) so")\n@post(a > 0)\npub rule go(a: Int) = { x = a; }\n\n');
  });

  it("finds the end of a clause behind what is only said in it, in a comment too", () => {
    const goneOf = (text: string) =>
      declsOf("a.slg", text)
        .flatMap(partsOf)
        .map((p) => p.gone);
    const clause = '@guard(\n  a > 0, // 5" and no :)\n  b == "//" else Bad,\n)\n';
    expect(goneOf(`${clause}rule go(a: Int) = { x = a; }\n`)).toEqual([clause]);
    // A text that nothing ends, in a body that is no program yet.
    expect(goneOf('@guard(a == "b)\nrule go(a: Int) = { x = a; }\n')).toHaveLength(1);
  });

  it("types a text anew without another word in it", () => {
    const words = (of: string) => of.replaceAll("// why", "").split(/\s+/).filter(Boolean);
    const other = untidy(new Rng(3), "{ let a = f(1, 2); let b = 3; return a; }");
    expect(words(other)).toEqual(words("{ let a = f(1, 2); let b = 3; return a; }"));
  });

  it("knows two folders apart by a text, and by a file that one has not", () => {
    const one = new Map([["a.slg", "1"]]);
    expect(another(one, new Map(one))).toBeUndefined();
    expect(another(one, new Map([["a.slg", "2"]]))).toStartWith("a.slg");
    expect(another(one, new Map([...one, [".a.slg.1", ""]]))).toStartWith(".a.slg.1");
  });
});
