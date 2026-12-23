// The TextMate grammar sees one line at a time and guesses a word's role from its neighbours; the tree-sitter parser knows it.
// Over every spec-lang text of the repository the guess is right.
import { expect, it, setDefaultTimeout } from "bun:test";
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { fences, programs, type Source } from "./files.ts";
import { KEYWORDS } from "./lexer.ts";
import { type Token, tokenize } from "./textmate.ts";
import { type Capture, captures, inScratch } from "./tree-sitter.ts";

// The whole repository, on a machine that may be busy
setDefaultTimeout(120_000);

/** What the parser calls a word, and the scopes the word may then have. */
const ROLES: Record<string, RegExp> = {
  keyword: /^(keyword|storage\.(type|modifier))\./,
  kind: /^storage\.type\.kind\./,
  constant: /^variable\.other\.constant\./,
  state: /^variable\.other\.state\./,
  declared: /^entity\.name\.(type|function)\./,
  label: /^(variable\.parameter|entity\.name\.type)\./,
  local: /^variable\.other\.readwrite\./,
  member: /^(variable\.other\.(property|constant)|entity\.name\.(function\.member|type))\./,
  called: /^(entity\.name\.(function\.call|type)|support|variable\.other\.constant)\./,
  note: /^entity\.name\.function\.decorator\./,
  hole: /^keyword\.other\.hole\./,
  path: /^entity\.name\.(namespace|type)\.|^punctuation\.accessor\./,
  language: /^entity\.name\.namespace\./,
};

/** What no name may look like. The `m` of `9.81[m/s²]` is a name to the parser and has the colour of a unit. */
const KEYWORD = /^(keyword\.(?!other\.(unit|hole))|storage\.modifier|storage\.type\.slg)/;

const QUERY = `
[(visibility) ${[...KEYWORDS]
  .filter((k) => k !== "pub")
  .map((k) => `"${k}"`)
  .join(" ")}] @keyword
(declaration kind: (path) @kind)
((declaration kind: (path) @_kind name: (identifier) @constant) (#eq? @_kind "const"))
((declaration kind: (path) @_kind name: (identifier) @state) (#eq? @_kind "state"))
((declaration kind: (path) @_kind name: (identifier) @declared) (#not-any-of? @_kind "const" "state"))
(parameter name: (identifier) @label)
(named_argument name: (identifier) @label)
(let_statement name: (identifier) @local)
(for_statement name: (identifier) @local)
(member name: (identifier) @member)
(method_call name: (identifier) @member)
(call function: (identifier) @called)
(note name: (path) @note)
(hole) @hole
(use_declaration path: (path) @path)
(foreign_body language: (identifier) @language)
(identifier) @name
`;

function wrong({ name, text }: Source, roles: Capture[]): string[] {
  const lines: Token[][] = text.split("\n").map(() => []);
  for (const t of tokenize(text)) lines[t.line]?.push(t);
  return roles.flatMap((r) => {
    const over = (lines[r.line] ?? []).filter((t) => t.start < r.end && t.start + t.text.length > r.start && t.text.trim() !== "");
    const has = (t: Token, scope?: RegExp) => scope !== undefined && t.scopes.some((s) => scope.test(s));
    const right = over.every((t) => (r.name === "name" ? !has(t, KEYWORD) : has(t, ROLES[r.name])));
    return right && over.length > 0
      ? []
      : [`${name}:${r.line + 1}: ${r.name} ${r.text} is ${over.map((t) => t.scopes.slice(1).join(" ")).join(", ") || "nothing"}`];
  });
}

it("every word has the colour of the role the parser gives it", () => {
  const sources = [...programs().filter((s) => !s.name.startsWith("src/golden/E-PARSE")), ...fences()];
  const roles = inScratch((dir) => {
    const query = join(dir, "roles.scm");
    writeFileSync(query, QUERY);
    return captures(sources, query);
  });
  expect([...roles.values()].flat().length).toBeGreaterThan(10_000);
  expect(sources.flatMap((s) => wrong(s, roles.get(s.name) ?? []))).toEqual([]);
});
