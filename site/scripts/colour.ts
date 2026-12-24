// Source in colour, by the grammars an editor uses: spec-lang by the one of editors/vscode, the rest by the ones VS Code
// has. The classes are those of the playground (play/src/page/base.css).

import { createRequire } from "node:module";
import { join } from "node:path";
import oniguruma from "vscode-oniguruma";
import textmate, { type IGrammar, type IRawGrammar } from "vscode-textmate";
import { ROOT } from "../../scripts/lib/files.ts";
import { toHtml } from "./html.ts";

const resolve = createRequire(import.meta.url).resolve;
const own = (file: string) => join(ROOT, "editors/vscode/syntaxes", file);
const known = (name: string) => resolve(`tm-grammars/grammars/${name}.json`);

/** The word after a fence, the scope of its grammar, and where that is. */
const LANGUAGES: Record<string, [scope: string, file: string]> = {
  slg: ["source.slg", own("slg.tmLanguage.json")],
  rust: ["source.rust", known("rust")],
  ts: ["source.ts", known("typescript")],
  ruby: ["source.ruby", known("ruby")],
  cpp: ["source.cpp", known("cpp")],
  bash: ["source.shell", known("shellscript")],
  sh: ["source.shell", known("shellscript")],
  json: ["source.json", known("json")],
  yaml: ["source.yaml", known("yaml")],
  toml: ["source.toml", known("toml")],
  sql: ["source.sql", known("sql")],
};

/** The first that is the start of one of a token's scopes, innermost scope first, says its class. */
const CLASSES: [scope: string, name: string][] = [
  ["comment", "comment"],
  ["punctuation.definition.comment", "comment"],
  ["meta.embedded", ""],
  ["meta.interpolation", ""],
  ["string.unquoted", ""],
  ["string", "text"],
  ["punctuation.definition.string", "text"],
  ["constant.character", "text"],
  ["constant.numeric", "number"],
  ["constant.language", "number"],
  ["keyword.other.unit", "number"],
  ["keyword.operator.wordlike", "word"],
  ["keyword.operator", ""],
  ["keyword", "word"],
  ["storage.type.annotation", "note"],
  ["storage", "word"],
  ["entity.name.function.decorator", "note"],
  ["punctuation.definition.decorator", "note"],
  ["entity.other.attribute-name", "note"],
  ["entity.name.type", "type"],
  ["entity.name.namespace", ""],
  ["support.type", "type"],
  ["support.class", "type"],
  ["variable.language", "word"],
];

await oniguruma.loadWASM(await Bun.file(resolve("vscode-oniguruma/release/onig.wasm")).arrayBuffer());

const files = new Map(Object.values(LANGUAGES));
const registry = new textmate.Registry({
  onigLib: Promise.resolve({
    createOnigScanner: (patterns) => new oniguruma.OnigScanner(patterns),
    createOnigString: (text) => new oniguruma.OnigString(text),
  }),
  // A language inside another one that is not here stays plain.
  loadGrammar: async (scope) => {
    const file = files.get(scope);
    return (file ? await Bun.file(file).json() : { scopeName: scope, patterns: [] }) as IRawGrammar;
  },
});

const grammars = new Map<string, IGrammar>();
for (const [language, [scope]] of Object.entries(LANGUAGES)) {
  const grammar = await registry.loadGrammar(scope);
  if (!grammar) throw new Error(`no grammar for ${scope}`);
  grammars.set(language, grammar);
}

function classOf(scopes: string[]): string {
  for (const scope of scopes.toReversed()) {
    const found = CLASSES.find(([start]) => scope === start || scope.startsWith(`${start}.`));
    if (found) return found[1];
  }
  return "";
}

/** Each line of a source as markup; as plain text when no grammar here knows its language. */
export function coloured(source: string, language = ""): string[] {
  const grammar = grammars.get(language);
  const lines = source.replace(/\n$/, "").split("\n");
  if (!grammar) return lines.map(toHtml);
  let state = textmate.INITIAL;
  return lines.map((line) => {
    const { tokens, ruleStack } = grammar.tokenizeLine(line, state);
    state = ruleStack;
    const parts: { name: string; text: string }[] = [];
    for (const token of tokens) {
      const text = line.slice(token.startIndex, token.endIndex);
      const name = text.trim() === "" ? (parts.at(-1)?.name ?? "") : classOf(token.scopes);
      const last = parts.at(-1);
      if (last?.name === name) last.text += text;
      else parts.push({ name, text });
    }
    return parts.map(({ name, text }) => (name ? `<span class="t-${name}">${toHtml(text)}</span>` : toHtml(text))).join("");
  });
}
