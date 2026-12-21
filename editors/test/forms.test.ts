// The colours of every form of the language card, written down. A change of a grammar shows here as a change of the
// snapshot: read it, then `bun test -u`.
import { expect, it, setDefaultTimeout } from "bun:test";
import { join } from "node:path";
import { read } from "./files.ts";
import { markdown, scopeOf, tokenize } from "./textmate.ts";
import { captures, GRAMMAR } from "./tree-sitter.ts";

setDefaultTimeout(120_000);

const FORMS = "editors/fixtures/forms.slg";

/** Each line of a text, and under it what each piece of it is called. */
function table(text: string, pieces: { line: number; text: string; name: string }[]): string {
  const rows = text.split("\n").map((l) => [l]);
  for (const p of pieces) rows[p.line]?.push(`    ${p.text}  ${p.name}`);
  return rows.flat().join("\n");
}

it("TextMate", () => {
  const text = read(FORMS);
  const pieces = tokenize(text).filter((t) => t.text.trim() !== "");
  expect(
    table(
      text,
      pieces.map((t) => ({ ...t, name: t.scopes.slice(1).join(" ") })),
    ),
  ).toMatchSnapshot();
});

it("tree-sitter", () => {
  const text = read(FORMS);
  const found = captures([{ name: FORMS, text }], join(GRAMMAR, "queries/highlights.scm")).get(FORMS) ?? [];
  expect(table(text, found)).toMatchSnapshot();
});

it("a fence in Markdown is spec-lang from its first line to its last, and nothing else is", () => {
  const text = read("editors/fixtures/fence.md");
  const lines = text.split("\n");
  const inside = tokenize(text, markdown).filter((t) => t.scopes.includes("meta.embedded.block.slg"));
  expect([...new Set(inside.map((t) => lines[t.line]?.trim()))]).toEqual([
    '@why("a {brace}")',
    "rule up(n: Int) = { total = total + n; }",
    "law l = a <= b;",
  ]);
  const named = new Map(inside.map((t) => [t.text, scopeOf(t)]));
  expect(named.get("rule")).toBe("storage.type.kind.slg");
  expect(named.get("up")).toBe("entity.name.function.slg");
  expect(named.get("law")).toBe("storage.type.kind.slg");
});

it("a fence keeps the scopes Markdown gives every other fence", () => {
  const fences = tokenize("```yaml\nx\n```\n```slg\nx\n```", markdown);
  const scopes = (line: number) => fences.filter((t) => t.line === line).map((t) => [t.text.replace("yaml", "slg"), t.scopes]);
  expect(scopes(3)).toEqual(scopes(0));
  expect(scopes(5)).toEqual(scopes(2));
});
