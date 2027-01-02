// What VS Code reads besides the grammars: the manifest, the language configuration and the snippets.
import { describe, expect, it, setDefaultTimeout } from "bun:test";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { isBuiltin } from "node:module";
import { join } from "node:path";
import { bundle, notices } from "../vscode/build.ts";
import { EXTENSION, json, programs, ROOT, read } from "./files.ts";
import { expand, snippets } from "./snippets.ts";
import { tokenize } from "./textmate.ts";
import { inScratch } from "./tree-sitter.ts";

setDefaultTimeout(300_000);

type Manifest = {
  main: string;
  contributes: {
    configuration: { properties: Record<string, { default: string; scope: string }> };
    commands: { command: string }[];
    languages: { id: string; configuration: string; icon: { light: string; dark: string } }[];
    problemMatchers: { pattern: { regexp: string; [group: string]: number | string }[] }[];
    walkthroughs: { steps: { description: string; media: { markdown: string } }[] }[];
    grammars: { scopeName: string; path: string }[];
    snippets: { language: string; path: string }[];
  };
};

type Pattern = string | { pattern: string; flags?: string };

type Configuration = {
  wordPattern: Pattern;
  indentationRules: { increaseIndentPattern: Pattern; decreaseIndentPattern: Pattern };
  onEnterRules: { beforeText: Pattern; afterText?: Pattern; action: { indent: string } }[];
  folding: { markers: { start: Pattern; end: Pattern } };
};

const regex = (p: Pattern) => (typeof p === "string" ? new RegExp(p) : new RegExp(p.pattern, p.flags));

const { contributes, main } = json<Manifest>(join(EXTENSION, "package.json"));
const configuration = json<Configuration>(join(EXTENSION, "language-configuration.json"));

const lines = programs()
  .filter((s) => !s.name.startsWith("src/golden/E-PARSE"))
  .flatMap((s) => {
    const kept: { text: string; code: string }[] = s.text.split("\n").map((text) => ({ text, code: "" }));
    // A line's code: what stands on it outside texts and comments.
    for (const t of tokenize(s.text)) {
      const line = kept[t.line];
      if (line && !t.scopes.some((x) => /^(string|comment)\./.test(x))) line.code += t.text;
    }
    return kept.map((l, i) => ({ ...l, where: `${s.name}:${i + 1}` }));
  });

describe("the manifest", () => {
  it("names files that exist and grammars by their own scope", () => {
    const paths = [
      ...contributes.languages.flatMap((l) => [l.configuration, l.icon.light, l.icon.dark]),
      ...contributes.snippets.map((s) => s.path),
      ...contributes.walkthroughs.flatMap((w) => w.steps.map((s) => s.media.markdown)),
    ];
    expect(paths.filter((p) => !existsSync(join(EXTENSION, p)))).toEqual([]);
    expect(contributes.grammars.map((g) => json<{ scopeName: string }>(join(EXTENSION, g.path)).scopeName)).toEqual(
      contributes.grammars.map((g) => g.scopeName),
    );
  });
});

describe("the commands", () => {
  const sources = [...new Bun.Glob("**/*.ts").scanSync(join(EXTENSION, "src"))]
    .map((f) => readFileSync(join(EXTENSION, "src", f), "utf8"))
    .join("\n");

  it("that the manifest and the walkthrough name are registered", () => {
    const steps = contributes.walkthroughs.flatMap((w) => w.steps.map((s) => s.description)).join("\n");
    const named = [
      ...contributes.commands.map((c) => c.command),
      ...[...steps.matchAll(/command:(spec-lang\.\w+)/g)].map((m) => m[1] as string),
    ];
    expect(named.length).toBeGreaterThan(3);
    expect(named.filter((c) => !sources.includes(`registerCommand("${c}"`))).toEqual([]);
  });

  it("that the server offers are not registered twice, and those it is asked for are its own", () => {
    const server = read("src/crates/lsp/src/server.rs") + read("src/crates/lsp/src/act.rs") + read("src/crates/lsp/src/lens.rs");
    const its = [...server.matchAll(/const (?:RUN|PIN|TO_MODULE|COVER|STORY|DIAGRAM): &str = "(spec-lang\.\w+)"/g)].map(
      (m) => m[1] as string,
    );
    expect(its.length).toBe(6);
    expect(its.filter((c) => sources.includes(`registerCommand("${c}"`))).toEqual([]);
    const asked = [...sources.matchAll(/\.ask\("(spec-lang\.\w+)"/g)].map((m) => m[1] as string);
    expect(asked.length).toBeGreaterThan(0);
    expect(asked.filter((c) => !its.includes(c))).toEqual([]);
    // What the server tells the editor to do itself.
    expect(server).toContain('"spec-lang.showStory"');
    expect(sources).toContain('registerCommand("spec-lang.showStory"');
  });
});

// The reports that the toolchain's own tests keep are what it says, to the letter.
describe("the problem matcher", () => {
  const [head, place] = (contributes.problemMatchers[0]?.pattern ?? []).map((p) => new RegExp(p.regexp)) as [RegExp, RegExp];
  const kept = [...new Bun.Glob("src/golden/**/*.txt").scanSync(ROOT)].map((f) => read(f).split("\n"));

  it("reads the code and the message of each mistake and each red check, which stands further in", () => {
    const heads = kept.flat().filter((l) => /^ *\w+\[[EFW]-[A-Z0-9-]+\]: /.test(l));
    expect(heads.filter((l) => !head.test(l))).toEqual([]);
    const red = heads.find((l) => l.includes("failure[F-LAW]")) ?? "";
    expect(red).toMatch(/^ /);
    expect(head.exec(red)?.slice(1, 3)).toEqual(["failure", "F-LAW"]);
  });

  it("reads the place below it: the file, where it begins and where it ends", () => {
    const places = kept.flatMap((lines) => lines.filter((_, i) => head.test(lines[i - 1] ?? "") && /^ *--> /.test(lines[i] as string)));
    expect(places.length).toBeGreaterThan(0);
    // Also one below a note or an empty line, which no head stands above.
    const all = kept.flat().filter((l) => /^ *--> /.test(l));
    expect([...places, ...all].filter((l) => !place.test(l))).toEqual([]);
    expect(place.exec("  --> todo/board.slg:11:15-11:19  in todo.board.add body")?.slice(1)).toEqual([
      "todo/board.slg",
      "11",
      "15",
      "11",
      "19",
    ]);
  });
});

describe("the client of the language server", () => {
  it("is one file that needs nothing but the editor", async () => {
    const built = await bundle();
    expect(built.outputs.length).toBe(1);
    const text = await (built.outputs[0] as Blob).text();
    const required = [...text.matchAll(/\brequire\("([^"]+)"\)/g)].map((m) => m[1] ?? "");
    expect([...new Set(required.filter((path) => !isBuiltin(path)))]).toEqual(["vscode"]);
    expect(main).toBe("./dist/extension.js");
  });

  it("is small, and says whose work is in it", async () => {
    const size = ((await bundle()).outputs[0] as Blob).size;
    expect(size).toBeLessThan(700_000);
    expect(notices()).toMatch(/^vscode-languageclient \d/m);
    expect(notices()).toMatch(/^@dagrejs\/graphlib \d/m);
    expect(notices()).not.toContain("not said");
  });

  it("reaches no network by itself", async () => {
    const own = [...new Bun.Glob("**/*.ts").scanSync(join(EXTENSION, "src"))].map((f) => readFileSync(join(EXTENSION, "src", f), "utf8"));
    expect(own.length).toBeGreaterThan(0);
    expect(own.filter((text) => /\bfetch\(|node:(https?|net|tls|dgram)|XMLHttpRequest|WebSocket/.test(text))).toEqual([]);
  });

  it("starts the program the setting names, which no workspace can set", () => {
    const setting = contributes.configuration.properties["spec-lang.server.path"];
    expect(setting).toMatchObject({ default: "spec-lang", scope: "machine" });
    expect(readFileSync(join(EXTENSION, "src/client.ts"), "utf8")).toContain('"spec-lang.server.path"');
  });
});

describe("the language configuration", () => {
  const { increaseIndentPattern, decreaseIndentPattern } = configuration.indentationRules;

  it("indents after a line that ends in an open bracket, and after no other", () => {
    const rule = regex(increaseIndentPattern);
    expect(lines.filter((l) => rule.test(l.text) !== /[{([]\s*$/.test(l.code)).map((l) => l.where)).toEqual([]);
  });

  it("takes the indent back on a line that starts with a closing bracket, and on no other", () => {
    const rule = regex(decreaseIndentPattern);
    expect(lines.filter((l) => rule.test(l.text) !== /^\s*[})\]]/.test(l.code)).map((l) => l.where)).toEqual([]);
  });

  it("indents the body on the line below its `=`, and nothing below another sign", () => {
    const after = (text: string) => configuration.onEnterRules.find((r) => regex(r.beforeText).test(text) && !r.afterText)?.action.indent;
    expect(after("law kept(t: Trace[hold]) =")).toBe("indent");
    expect(after('fn f(t: Text = "a = b") -> Int = ')).toBe("indent");
    expect(["assert a ==", "assert a <=", "// a =", 'let t = "a =', "let x = 1;"].map(after)).toEqual(Array(5).fill(undefined));
  });

  it("goes on with a comment that is split in two", () => {
    const split = configuration.onEnterRules.find((r) => r.afterText);
    expect(regex(split?.beforeText ?? "x").test("  // one half")).toBe(true);
    expect(regex(split?.beforeText ?? "x").test("let x = 1; // one half")).toBe(false);
  });

  it("takes a name, and a number with its unit, for one word", () => {
    const words = new RegExp(regex(configuration.wordPattern), "gu");
    const found = "seats[n_1] = 19.99USD + 80°C * 70% in 0..<größe;".match(words);
    expect(found).toEqual(["seats", "n_1", "19.99USD", "80°C", "70%", "in", "0", "größe"]);
  });

  it("folds between region comments", () => {
    const { start, end } = configuration.folding.markers;
    expect([regex(start).test("  // #region seats"), regex(end).test("  // #endregion")]).toEqual([true, true]);
    expect(lines.filter((l) => regex(start).test(l.text))).toEqual([]);
  });
});

describe("the snippets", () => {
  it("have a prefix of their own and say what they teach", () => {
    const all = Object.values(snippets);
    expect(new Set(all.map((s) => s.prefix)).size).toBe(all.length);
    expect(all.filter((s) => s.description.length < 20)).toEqual([]);
  });

  it("parse with the reference grammar as they are typed, each alone and all in one module", () => {
    inScratch((dir) => {
      const texts = Object.values(snippets).map(expand);
      for (const [i, text] of [...texts, texts.join("\n")].entries()) writeFileSync(join(dir, `${i}.slg`), text);
      const check = Bun.spawnSync([join(ROOT, "bin/slg-check"), dir]);
      expect(check.stderr.toString()).toBe("");
      const all = texts.length + 1;
      expect(check.stdout.toString()).toBe(`asked: ${all} slg blocks\nslg: ${all} blocks, 0 failed\n`);
    });
  });
});
