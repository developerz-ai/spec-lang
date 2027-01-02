// The lists of what a release promises: how they are read, and what breaks them.
import { describe, expect, it } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { ROOT } from "../lib/files.ts";
import { undescribed, unshown } from "./promised.ts";
import { added, broken, options, ownCommands, ownFlags, type Promises, signatures, tools, withNumbers, written } from "./promises.ts";
import { forms, type Seen, see } from "./replies.ts";

const none: Promises = { version: "1.0.0", codes: [], reserved: [], names: {}, kinds: [], notes: {}, options: {}, tools: {}, replies: {} };

describe("the sources have", () => {
  const now = written();

  it("codes, words, names, notes and tools", () => {
    expect(now.codes.length).toBeGreaterThan(50);
    expect(now.codes).toContain("E-PARSE");
    expect(now.reserved).toContain("if");
    expect(now.reserved).toContain("true");
    expect(now.names["List.max"]).toBe("@fails(Missing) fn max[K: Key](f: T -> K = it) -> T");
    expect(now.names["cli: out.line"]).toBe("@uses(out.write) rule line(text: Text)");
    expect(now.names.next_every).toBeUndefined();
    expect(now.kinds).toEqual(expect.arrayContaining(["flow", "rule", "type"]));
    expect(now.notes["@guard"]).toEqual(["rule", "task"]);
    expect(now.notes["@place"]).toBeUndefined();
    expect(now.tools.edit?.arguments["edits[].op"]).toContain("rename");
    expect(now.tools.edit?.required).toEqual(["edits[].op", "edits[].target"]);
  });

  it("a signature for each declaration, without its reason, its examples and its body", () => {
    const source = `// A comment.
@why("so")
@allows(on)
note every(d: Time where self > 0s) = next_every;

@cases(
  (1) -> 2,
)
fn helper(n: Int) -> Int = {
  return n + 1;
}

pub type Leg = reply | request;

handler net {
  @why("loses it")
  test drop(n: Int, leg: Leg = reply) = foreign engine "net.drop";
}

type Text {
  fn size -> Int;
}
`;
    expect(signatures(source)).toEqual([
      ["@every", "@allows(on) note every(d: Time where self > 0s)"],
      ["Leg", "type Leg = reply | request"],
      ["net", "handler net"],
      ["net.drop", "test drop(n: Int, leg: Leg = reply)"],
      ["Text", "type Text"],
      ["Text.size", "fn size -> Int"],
    ]);
  });
});

it("the options of a command are those a shell completes; what is for the toolchain itself is not among them", () => {
  const by = "complete -c spec-lang -n '__fish_seen_subcommand_from";
  const lines = [
    "complete -c spec-lang -n '__fish_use_subcommand' -f -a test -d 'Check it.'",
    `${by} test' -l json`,
    `${by} test' -l seed -r`,
    `${by} test' -l on -x -a 'rust ts'`,
    "complete -c spec-lang -n '__fish_use_subcommand' -f -a lir -d 'The LIR.'",
    `${by} lir' -l eval`,
  ];
  expect(options(lines.join("\n"), ["lir"])).toEqual({
    test: { "--json": "nothing", "--on": ["rust", "ts"], "--seed": "a value" },
  });
});

it("what is for the toolchain itself is what its help says, and docs/STABILITY.md names it", () => {
  expect(ownCommands("Begin.\n\nFor work on the toolchain\nitself: parse, lir.\n")).toEqual(["parse", "lir"]);
  expect(() => ownCommands("Begin.")).toThrow("does not say which");
  const help = (command: string) => readFileSync(join(ROOT, `src/crates/cli/src/help/${command}.txt`), "utf8");
  const commands = [...new Bun.Glob("*.txt").scanSync(join(ROOT, "src/crates/cli/src/help"))].map((f) => f.replace(".txt", ""));
  const own = commands.flatMap((command) => ownFlags(help(command)).map((flag) => `\`${command} ${flag}\``));
  expect(own).toContain("`build --batch`");
  const [row = ""] = /^\| \*\*The commands and their options\*\* \|.*$/m.exec(readFileSync(join(ROOT, "docs/STABILITY.md"), "utf8")) ?? [];
  expect([...row.matchAll(/`\w+ --[\w-]+`/g)].map(([named]) => named).sort()).toEqual(own.sort());
});

describe("the form of an answer", () => {
  const seen: Seen = new Map();
  const reply = (result: object, diagnostics: object[] = []) => ({ verb: "edges", ok: true, program: null, result, diagnostics }) as never;
  see(seen, "edges", reply({ decl: "m.f", choices: [{ at: "x", holds: { world: { "m.n": "1" } } }] }));
  see(seen, "edges", reply({ decl: "m.g", choices: [{ at: "y" }], runs: 1.5 }, [{ code: "E-X", span: null }]));
  see(seen, "edges", reply({ decl: "m.g", choices: [], runs: 2 }, [{ code: "E-X", span: { file: "a.slg" } }]));
  see(seen, "edges", reply({ why: "no such name" }));
  see(seen, "land", reply({ stage: "check", side: "old" }));

  it("has each key with its kinds, and says which is not there each time", () => {
    expect(forms(seen)).toEqual({
      "a diagnostic": { code: "text", span: "a place in a file|null" },
      "a place in a file": { file: "text" },
      "a program with errors": { side: "text", stage: "text" },
      "a question without an answer": { why: "text" },
      edges: {
        choices: "list",
        "choices[]": "object",
        "choices[].at": "text",
        "choices[].holds.world": "object",
        "choices[].holds.world.*": "text",
        "choices[].holds?": "object",
        decl: "text",
        "runs?": "number",
      },
      "every answer": { diagnostics: "list", "diagnostics[]": "a diagnostic", ok: "bool", program: "null", result: "object", verb: "text" },
    });
  });

  it("needs a question that shows a key, and a line that describes it", () => {
    const sources: [string, string][] = [["x.rs", 'o.set("decl", d).set_opt(\n "rare", r)\n#[cfg(test)] o.set("toy", 1)']];
    expect(unshown(sources, new Set(["decl"]))).toEqual(["no question shows the key rare of x.rs"]);
    const readme = "\n### The reply\n`a` has `decl`, and `at` a place.\n### Tools for an agent\n`file`";
    expect(undescribed(readme, { edges: { decl: "text", "all[].at?": "text", "world.*": "text" } })).toEqual([
      "src/README.md does not say what all is, of edges",
      "src/README.md does not say what world is, of edges",
    ]);
  });
});

describe("what a major version promises", () => {
  const then: Promises = {
    ...none,
    codes: ["E-A", "E-B"],
    reserved: ["if"],
    names: { "List.map": "fn map() -> Int", now: "fn now -> Time" },
    notes: { "@on": ["fn", "rule"] },
    options: { test: { "--json": "nothing", "--on": ["ruby", "ts"], "--seed": "a value" }, view: {} },
    tools: { view: { arguments: { as: ["class", "state"], decl: "string" }, required: [] }, edit: { arguments: {}, required: [] } },
    replies: { test: { "a?": "int", b: "int", c: "text", "d[]": "int" }, view: { x: "int|null" } },
  };

  it("is broken by nothing that is new, and that is said for the changelog", () => {
    const more: Promises = {
      ...then,
      codes: [...then.codes, "E-C"],
      names: { ...then.names, "List.max": "fn max -> Int" },
      notes: { "@on": ["fn", "rule", "task"] },
      options: { ...then.options, test: { ...then.options.test, "--on": ["cpp", "ruby", "ts"], "--new": "nothing" } },
      tools: { ...then.tools, view: { arguments: { as: ["class", "state", "calls"], decl: "string", kind: "string" }, required: [] } },
      replies: { ...then.replies, test: { a: "int", b: "int", c: "text", "d[]": "int", "e?": "int" }, view: { x: "int" } },
    };
    expect(broken(then, more)).toEqual([]);
    expect(added(then, more)).toEqual([
      "the code E-C",
      "the name List.max",
      "the note @on on a task",
      "test --new",
      "the tool view: kind",
      "test: the key e",
    ]);
  });

  it("is broken by what is gone, by another kind, and by what is newly asked for", () => {
    const less: Promises = {
      ...none,
      codes: ["E-A"],
      reserved: ["if", "task"],
      names: { "List.map": "fn map() -> Text" },
      notes: { "@on": ["rule"] },
      options: { test: { "--json": "a value", "--on": ["ts"] } },
      tools: { view: { arguments: { as: ["class"], seed: "integer" }, required: ["seed"] } },
      replies: { test: { "b?": "int", c: "int|text" } },
    };
    expect(broken(then, less)).toEqual([
      "the code E-B is gone",
      "task is a reserved word now, and may have been a name",
      "List.map was `fn map() -> Int` and is `fn map() -> Text`",
      "the name now is gone",
      "@on means nothing on a fn any more",
      "test: --json took nothing and takes a value",
      "test: --on took ruby | ts and takes ts",
      "test: the option --seed is gone",
      "the command view is gone",
      "the tool view: as was class | state and is class",
      "the tool view: the argument decl is gone",
      "the tool view asks for seed now",
      "the tool edit is gone",
      "test: the key a is gone",
      "test: the key b was there each time and is not now",
      "test: c was text and is int|text",
      "test: the key d[] is gone",
      "the answer view is gone",
    ]);
  });
});

describe("a number that comes out whole", () => {
  const seconds = (kind: string, key = "built?"): Promises => ({ ...none, replies: { bench: { [key]: kind } } });

  it("breaks no promise, and a whole number that is none any more does", () => {
    expect(broken(seconds("number"), seconds("int"))).toEqual([]);
    expect(broken(seconds("null|number"), seconds("int|null"))).toEqual([]);
    expect(broken(seconds("int"), seconds("number"))).toEqual(["bench: built was int and is number"]);
    expect(broken(seconds("number"), seconds("text"))).toEqual(["bench: built was number and is text"]);
  });

  it("is written down as what it was promised to be", () => {
    expect(withNumbers(seconds("number"), seconds("int"))).toEqual(seconds("number"));
    expect(withNumbers(seconds("null|number"), seconds("int|null", "built"))).toEqual(seconds("null|number", "built"));
    expect(withNumbers(seconds("int"), seconds("int"))).toEqual(seconds("int"));
    expect(withNumbers(undefined, seconds("int"))).toEqual(seconds("int"));
  });
});

it("an argument of a tool is read with its type, also inside a list", () => {
  const schema = {
    required: ["all"],
    properties: { all: { type: "array", items: { type: "object", required: ["op"], properties: { op: { enum: ["a"] } } } } },
  };
  expect(tools(JSON.stringify([{ name: "t", inputSchema: schema }]))).toEqual({
    t: { arguments: { all: "array of object", "all[].op": ["a"] }, required: ["all", "all[].op"] },
  });
});
