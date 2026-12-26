// The tree-sitter grammar and its queries, over every spec-lang text of the repository.
import { describe, expect, it, setDefaultTimeout } from "bun:test";
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fences, programs, type Source } from "./files.ts";
import { type Kind, lex } from "./lexer.ts";
import { type Capture, captures, GRAMMAR, inScratch, refused, treeSitter } from "./tree-sitter.ts";

// The whole repository, on a machine that may be busy
setDefaultTimeout(300_000);

const HIGHLIGHTS = join(GRAMMAR, "queries/highlights.scm");
/** Version 14 is the newest that Neovim 0.9 and 0.10 load. */
const ABI = "14";

const parsed = [...programs().filter((s) => !s.name.startsWith("src/golden/E-PARSE")), ...fences()];

describe("the parser", () => {
  it("is what grammar.js generates: run `bun run generate` in editors/", () => {
    const files = (dir: string) =>
      new Map(
        readdirSync(dir, { recursive: true, withFileTypes: true })
          .filter((f) => f.isFile())
          .map((f) => {
            const path = join(f.parentPath, f.name);
            return [path.slice(dir.length), readFileSync(path, "utf8")];
          }),
      );
    inScratch((dir) => {
      expect(treeSitter(["generate", "--abi", ABI, "-o", dir]).ok).toBe(true);
      expect(files(join(GRAMMAR, "src"))).toEqual(files(dir));
    });
  });

  it("builds the trees of test/corpus", () => {
    const { ok, stdout, stderr } = treeSitter(["test"]);
    if (!ok) throw new Error(stdout + stderr);
  });

  it("parses every program and every fence without an ERROR node", () => {
    expect(parsed.length).toBeGreaterThan(200);
    expect(refused(parsed)).toEqual([]);
  });

  it("refuses the programs that show the parser refusing one", () => {
    // What is wrong inside a literal is read by whoever reads what it stands for. A text inside the braces of a text is
    // coloured as one: where the outer one ends is what the compiler says. And a keyword in the place of a name is one here.
    const taken = [
      "E-PARSE-LEX/bytes-escape",
      "E-PARSE-LEX/theirs",
      "E-PARSE/text-inside-a-text",
      "E-PARSE/text-inside-an-argument",
      "E-PARSE/true-and-false",
    ].map((name) => `src/golden/${name}/main.slg`);
    const cases = programs().filter((s) => s.name.startsWith("src/golden/E-PARSE"));
    const broken = cases.filter((s) => !taken.includes(s.name));
    expect(broken.length).toBeGreaterThan(0);
    // README.md, Limits, names these five and no others.
    expect(refused(cases)).toEqual(broken.map((s) => s.name));
    expect(cases.length - broken.length).toBe(taken.length);
  });
});

/** The nodes of each text that two patterns call by different names. */
function twice(found: Map<string, Capture[]>): string[] {
  return [...found].flatMap(([name, all]) => {
    const seen = new Map<string, Capture>();
    return all.flatMap((c) => {
      const at = `${c.line}:${c.start}-${c.end}`;
      const other = seen.get(at);
      seen.set(at, c);
      return other && other.name !== c.name ? [`${name}:${c.line + 1}: ${c.text} is ${other.name} and ${c.name}`] : [];
    });
  });
}

/** A module where `word` stands wherever the grammar takes a name. */
const everywhere = (word: string) =>
  `use a.W;
@W(W: 1) W W[W](W: Int, @W W: W) -> W = {
  let W = W(W);
  for W in ?W { a.W = a.W(W) + a.W[W]; }
  return match W { W(W) => W; }
}
@a.W a.W W() = foreign W "W";
const W: W = 1;
state W: W;`.replace(/\bW\b/g, word);

describe("the highlight query", () => {
  const found = captures(parsed, HIGHLIGHTS);

  it("gives no node two names, so the order of its patterns cannot matter", () => {
    expect(twice(found)).toEqual([]);
  });

  it("gives a word one name wherever it stands, also one that means something elsewhere", () => {
    const words = ["none", "true", "it", "self", "_", "u8", "Seat", "CAP", "word"].map((w) => ({ name: w, text: everywhere(w) }));
    expect(refused(words)).toEqual([]);
    expect(twice(captures(words, HIGHLIGHTS))).toEqual([]);
  });

  it("has no helper captures: Helix lets one take the colour of the word it is on", () => {
    expect(readFileSync(HIGHLIGHTS, "utf8")).not.toMatch(/@_/);
  });

  it("leaves nothing without a colour but names in lower case", () => {
    const plain = parsed.flatMap((s) => uncaptured(s, found.get(s.name) ?? []).map((t) => `${s.name}: ${t}`));
    expect(plain).toEqual([]);
  });
});

/** The tokens of a text that no capture covers, but for names in lower case: those are variables. */
function uncaptured({ text }: Source, all: Capture[]): string[] {
  const lines = text.split("\n");
  const covered = lines.map((l) => new Uint8Array(l.length));
  for (const c of all) covered[c.line]?.fill(1, c.start, c.end);
  const starts = [0];
  for (const l of lines) starts.push((starts.at(-1) as number) + l.length + 1);
  const judged: Kind[] = ["number", "comment", "symbol", "name"];
  let line = 0;
  return lex(text).flatMap((t) => {
    while ((starts[line + 1] as number) <= t.start) line++;
    const column = t.start - (starts[line] as number);
    if (!judged.includes(t.kind) || (t.kind === "name" && /^\P{Lu}/u.test(t.text))) return [];
    return covered[line]?.subarray(column, column + t.text.length).every(Boolean) ? [] : [`${line + 1}: ${t.text}`];
  });
}

describe("the other queries", () => {
  const forms = parsed.filter((s) => s.name === "editors/fixtures/forms.slg");

  it('inject a regex into re"..." and nothing into other texts', () => {
    const found = [...captures(forms, join(GRAMMAR, "queries/injections.scm")).values()].flat();
    expect(found.filter((c) => c.name === "injection.content" && !c.text.startsWith("//")).map((c) => c.text)).toEqual(["a+\\d{2}"]);
  });

  it("fold blocks, parameter lists and declarations", () => {
    const source = { name: "f", text: "use a;\nuse b;\nrule f(\n  a: Int,\n) = {\n  g();\n}\n" };
    inScratch((dir) => {
      const file = join(dir, "f.slg");
      writeFileSync(file, source.text);
      const { stdout } = treeSitter(["query", join(GRAMMAR, "queries/folds.scm"), "--captures", file]);
      const folds = [...stdout.matchAll(/fold, start: \((\d+), \d+\), end: \((\d+), \d+\)/g)].map((m) => `${m[1]}-${m[2]}`);
      expect([...new Set(folds)].filter((f) => f.split("-")[0] !== f.split("-")[1])).toEqual(["2-6", "2-4", "4-6"]);
    });
  });
});
