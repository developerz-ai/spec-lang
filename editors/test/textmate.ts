// The engine VS Code colours with, loaded with this extension's grammars and VS Code's own Markdown grammar.
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";
import oniguruma from "vscode-oniguruma";
import textmate, { type IGrammar, type IRawGrammar, type IRawTheme } from "vscode-textmate";
import { EDITORS, EXTENSION, json } from "./files.ts";

export type Token = { line: number; start: number; text: string; scopes: string[] };

const GRAMMARS: Record<string, string> = {
  "source.slg": join(EXTENSION, "syntaxes/slg.tmLanguage.json"),
  "markdown.slg.codeblock": join(EXTENSION, "syntaxes/slg.markdown.tmLanguage.json"),
  "text.html.markdown": join(EDITORS, "node_modules/tm-grammars/grammars/markdown.json"),
};

await oniguruma.loadWASM(readFileSync(createRequire(import.meta.url).resolve("vscode-oniguruma/release/onig.wasm")));

const registry = new textmate.Registry({
  onigLib: Promise.resolve({
    createOnigScanner: (patterns) => new oniguruma.OnigScanner(patterns),
    createOnigString: (text) => new oniguruma.OnigString(text),
  }),
  // The Markdown grammar drops the fence of a language whose grammar is missing: those get one without a rule.
  loadGrammar: async (scope) =>
    GRAMMARS[scope] ? json<IRawGrammar>(GRAMMARS[scope]) : ({ scopeName: scope, patterns: [] } as unknown as IRawGrammar),
  getInjections: (scope) => (scope === "text.html.markdown" ? ["markdown.slg.codeblock"] : undefined),
});

async function grammar(scope: string): Promise<IGrammar> {
  const loaded = await registry.loadGrammar(scope);
  if (!loaded) throw new Error(`no grammar for ${scope}`);
  return loaded;
}

export const slg = await grammar("source.slg");
export const markdown = await grammar("text.html.markdown");

export function tokenize(text: string, by: IGrammar = slg): Token[] {
  const out: Token[] = [];
  let state = textmate.INITIAL;
  text.split("\n").forEach((line, i) => {
    const { tokens, ruleStack } = by.tokenizeLine(line, state);
    state = ruleStack;
    // The engine counts the line's end as a character of its last token.
    for (const t of tokens) {
      const piece = line.slice(t.startIndex, t.endIndex);
      if (piece !== "") out.push({ line: i, start: t.startIndex, text: piece, scopes: t.scopes });
    }
  });
  return out;
}

/** The innermost scope: what a theme looks at first. */
export const scopeOf = (t: Token): string => t.scopes.at(-1) ?? "";

/** The colour a theme gives each character of each line. */
export function colours(text: string, theme: IRawTheme): string[][] {
  registry.setTheme(theme);
  const names = registry.getColorMap();
  let state = textmate.INITIAL;
  return text.split("\n").map((line) => {
    const { tokens, ruleStack } = slg.tokenizeLine2(line, state);
    state = ruleStack;
    const out: string[] = [];
    for (let i = 0; i < tokens.length; i += 2) {
      const end = tokens[i + 2] ?? line.length;
      const colour = names[((tokens[i + 1] as number) >>> 15) & 0x1ff] as string;
      out.push(...Array<string>(end - (tokens[i] as number)).fill(colour));
    }
    return out;
  });
}
