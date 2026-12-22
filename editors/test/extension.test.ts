// What VS Code reads besides the grammars: the manifest, the language configuration and the snippets.
import { describe, expect, it, setDefaultTimeout } from "bun:test";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { isBuiltin } from "node:module";
import { join } from "node:path";
import { EXTENSION, json, programs, ROOT } from "./files.ts";
import { expand, snippets } from "./snippets.ts";
import { tokenize } from "./textmate.ts";
import { inScratch } from "./tree-sitter.ts";

setDefaultTimeout(120_000);

type Manifest = {
  main: string;
  contributes: {
    configuration: { properties: Record<string, { default: string; scope: string }> };
    languages: { id: string; configuration: string }[];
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
    const paths = [...contributes.languages.map((l) => l.configuration), ...contributes.snippets.map((s) => s.path)];
    expect(paths.filter((p) => !existsSync(join(EXTENSION, p)))).toEqual([]);
    expect(contributes.grammars.map((g) => json<{ scopeName: string }>(join(EXTENSION, g.path)).scopeName)).toEqual(
      contributes.grammars.map((g) => g.scopeName),
    );
  });
});

describe("the client of the language server", () => {
  const source = join(EXTENSION, "src/extension.ts");

  it("is one file that needs nothing but the editor", async () => {
    const built = await Bun.build({ entrypoints: [source], target: "node", format: "cjs", external: ["vscode"] });
    expect(built.outputs.length).toBe(1);
    const text = await (built.outputs[0] as Blob).text();
    const required = [...text.matchAll(/\brequire\("([^"]+)"\)/g)].map((m) => m[1] ?? "");
    expect([...new Set(required.filter((path) => !isBuiltin(path)))]).toEqual(["vscode"]);
    expect(main).toBe("./dist/extension.js");
  });

  it("starts the program the setting names, which no workspace can set", () => {
    const setting = contributes.configuration.properties["spec-lang.server.path"];
    expect(setting).toMatchObject({ default: "spec-lang", scope: "machine" });
    expect(readFileSync(source, "utf8")).toContain('"spec-lang.server.path"');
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
      expect(check.stdout.toString()).toBe(`slg: ${texts.length + 1} blocks, 0 failed\n`);
    });
  });
});
