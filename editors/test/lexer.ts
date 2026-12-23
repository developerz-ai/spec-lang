// The language's own tokens, read out of docs/idea/25-grammar.md, so what the editors colour is judged by the language
// and not by a second list kept here. A word that is a keyword somewhere is still a `name`: which it is depends on
// where it stands, and only a parser knows.
import { read } from "./files.ts";

export type Kind = "number" | "text" | "comment" | "name" | "symbol" | "error";
export type Lexeme = { kind: Kind; start: number; text: string };

const GRAMMAR = "docs/idea/25-grammar.md";

const grammar = /```text\n(.*?)```/s.exec(read(GRAMMAR))?.[1] ?? "";

/** The pattern of one terminal, written for Python's `re`, as the same pattern here. */
function terminal(name: string): RegExp {
  const source = new RegExp(`^${name}(?:\\.\\d+)?: /(.*)/$`, "m").exec(grammar)?.[1];
  if (source === undefined) throw new Error(`no terminal ${name} in ${GRAMMAR}`);
  const same = source.replaceAll("[^\\W\\d²³]", "(?![\\p{Nd}²³])[\\p{L}\\p{N}_]").replaceAll("\\w", "[\\p{L}\\p{N}_]");
  return new RegExp(same, "uy");
}

const PATTERNS: [Kind, RegExp][] = [
  ["comment", terminal("COMMENT")],
  ["number", terminal("NUM")],
  ["text", terminal("TEXT")],
  ["name", terminal("NAME")],
];

/** `"else"`, and `/in\b|∈/`, which spells one operator as a word and as a sign. */
const quoted = [...grammar.replace(/^\/\/.*$/gm, "").matchAll(/"([^"\s]+)"/g)].map((m) => m[1] as string);
const spelled = [...grammar.matchAll(/\/([a-z]+)\\b\|(\S)\//g)];

export const KEYWORDS = new Set([...quoted.filter((q) => /^[a-z]+$/.test(q)), ...spelled.map((m) => m[1] as string)]);

const SYMBOLS = [...new Set([...quoted.filter((q) => !/^[a-z]+$/.test(q)), ...spelled.map((m) => m[2] as string)])].sort(
  (a, b) => b.length - a.length,
);

function next(text: string, start: number): Lexeme {
  for (const [kind, pattern] of PATTERNS) {
    pattern.lastIndex = start;
    const found = pattern.exec(text)?.[0];
    if (found) return { kind, start, text: found };
  }
  const symbol = SYMBOLS.find((s) => text.startsWith(s, start));
  if (symbol) return { kind: "symbol", start, text: symbol };
  // A text that does not end is an error up to the end of its line.
  const rest = text.slice(start);
  return {
    kind: "error",
    start,
    text: rest.startsWith('"') ? (/^.*/.exec(rest)?.[0] ?? "") : String.fromCodePoint(rest.codePointAt(0) ?? 0),
  };
}

export function lex(text: string): Lexeme[] {
  const out: Lexeme[] = [];
  const space = /\s+/y;
  let at = 0;
  while (at < text.length) {
    space.lastIndex = at;
    at += space.exec(text)?.[0].length ?? 0;
    if (at >= text.length) break;
    const lexeme = next(text, at);
    out.push(lexeme);
    at += lexeme.text.length;
  }
  return out;
}

/** The `{expr}` parts of a text, without their braces. The first `}` ends one; a prefixed text has none. */
export function interpolations(text: Lexeme): { start: number; text: string }[] {
  if (!text.text.startsWith('"')) return [];
  return [...text.text.matchAll(/\\u\{[^}]*\}|\\.|\{([^}]*)\}/g)].flatMap((m) =>
    m[1] === undefined ? [] : [{ start: text.start + m.index + 1, text: m[1] }],
  );
}
