// The TextMate grammar against the language's own lexer, over every spec-lang text of the repository.
import { describe, expect, it, setDefaultTimeout } from "bun:test";
import { fences, programs, read, type Source } from "./files.ts";
import { interpolations, KEYWORDS, type Kind, type Lexeme, lex } from "./lexer.ts";
import { type Token, tokenize } from "./textmate.ts";

// The whole repository, on a machine that may be busy
setDefaultTimeout(300_000);

/** The scopes each kind of token may have. A name is the only one whose colour depends on where it stands. */
const SCOPES: Record<Kind, RegExp> = {
  number: /^(constant\.numeric|keyword\.other\.unit)\./,
  text: /^(string|constant\.character\.escape|punctuation\.definition\.string|storage\.type\.string)\./,
  comment: /^(comment|punctuation\.definition\.comment)\./,
  name: /^(keyword|storage|entity\.name|variable|support|constant\.language)\./,
  symbol: /^(keyword\.operator|punctuation)\./,
  error: /^invalid\.illegal\./,
};

type Piece = Token & { offset: number };

function pieces(text: string): Piece[] {
  const starts = [0];
  for (const m of text.matchAll(/\n/g)) starts.push(m.index + 1);
  return tokenize(text).map((t) => ({ ...t, offset: (starts[t.line] as number) + t.start }));
}

/** Whether the coloured pieces of one token are what its kind allows. */
function agrees({ kind, text }: Lexeme, over: Piece[]): boolean {
  const scopes = (p: Piece) => p.scopes.join(" ");
  if (over.map((p) => p.text).join("") !== text) return false;
  // A text that does not end is a string whose opening quote is marked.
  if (kind === "error" && text.startsWith('"'))
    return scopes(over[0] as Piece).includes(" invalid.") && over.every((p) => scopes(p).includes(" string."));
  // A name, a sign or a stray character is one piece: it never has two colours.
  if (/^(name|symbol|error)$/.test(kind) && over.length !== 1) return false;
  return over.every((p) => p.scopes.some((s) => SCOPES[kind].test(s)));
}

function disagreements(text: string): string[] {
  const all = pieces(text);
  const found = all.filter((p) => p.scopes.length === 1 && p.text.trim() !== "").map((p) => `${p.text} has no scope`);
  let at = 0;
  const check = (lexemes: Lexeme[], from: number) => {
    for (const lexeme of lexemes) {
      const start = from + lexeme.start;
      while (at < all.length && (all[at] as Piece).offset < start) at++;
      const first = at;
      // What stands in braces is judged as the tokens it holds, then the whole text as one.
      for (const inner of lexeme.kind === "text" ? interpolations(lexeme) : []) {
        check(lex(inner.text), from + inner.start);
      }
      let end = first;
      while (end < all.length && (all[end] as Piece).offset < start + lexeme.text.length) end++;
      const over = all.slice(first, end);
      // The lexer reads `..` as two dots, which no parser accepts; the grammar marks the pair.
      if (lexeme.text === "." && over.concat(all[first - 1] ?? []).some((p) => p.text === "..")) continue;
      if (!agrees(lexeme, over)) {
        found.push(`${lexeme.kind} ${lexeme.text} is ${over.map((p) => `${p.text}<${p.scopes.slice(1).join(" ")}>`).join(" ")}`);
      }
    }
  };
  check(lex(text), 0);
  return found;
}

const report = (sources: Source[]) => sources.flatMap((s) => disagreements(s.text).map((d) => `${s.name}: ${d}`));
const illegal = (s: Source) => tokenize(s.text).filter((t) => t.scopes.some((x) => x.startsWith("invalid.")));

describe("every token has the colour of its kind", () => {
  it("in every program", () => {
    const found = programs();
    expect(found.length).toBeGreaterThan(100);
    expect(report(found)).toEqual([]);
  });

  it("in every fence of every document", () => {
    const found = fences();
    expect(found.length).toBeGreaterThan(100);
    expect(report(found)).toEqual([]);
  });

  it("in tokens written to be hard", () => {
    const hard = [
      "x² + KP² * it² . a² mod³ m[k]²",
      "0xFF_FF 0xg 2em 1e5m 1e-9 80°C 5µs 5μs 70% 5u64 1..=n 0..<9 1.5..=2 10_000ms",
      're"^a{2}\\d$" date"2026-11-24" Re"x" a1"x" "a\\"b" "\\\\" "//" // "x"',
      "¬a ∧ b ∨ c ⇒ d ∈ e → f ≤ g ≥ h ≠ i × j ÷ k ± l",
      "élan µs ñ_1 名前 = Ünit;",
      "a.in.where.match(mod, if: 1) and f(match) ; match == 3",
      "a ' b $ c # d & e ` f ~ g \\ h !",
      'let a = "never closed // not a comment',
      "a. ; @ ; ? ; 9.81[m.s'2]",
    ];
    expect(report(hard.map((text) => ({ name: text, text })))).toEqual([]);
  });
});

describe("what is marked as an error", () => {
  it("is in the programs that show the parser refusing one, and nowhere else", () => {
    const marked = [...programs(), ...fences()].filter((s) => illegal(s).length > 0);
    expect(marked.filter((s) => !s.name.startsWith("src/golden/E-PARSE"))).toEqual([]);
  });

  it.each([
    ['"abc', '"'],
    ['"\\q"', "\\q"],
    ['"a {b"', "{"],
    ["1..200", ".."],
    ["n * $5", "$"],
  ])("%s", (text, wrong) => {
    expect(illegal({ name: "", text }).map((t) => t.text)).toEqual([wrong]);
  });
});

describe("keywords", () => {
  const scopes = (text: string) => new Map(tokenize(text).map((t) => [t.text, t.scopes.at(-1) as string]));
  const PLACES: Record<string, string> = {
    use: "use a;",
    pub: "pub fn f();",
    machine: "fn f() = machine { }",
    foreign: 'fn f() = foreign c "x";',
    let: "let x = 1;",
    var: "var x = 1;",
    for: "for x in xs { }",
    own: "f(own x)",
    ref: "f(ref x)",
    mut: "f(mut x)",
    else: "a else b",
  };
  const place = (word: string) => PLACES[word] ?? (/^(if|match|while|return|assert|fail|not)$/.test(word) ? `${word} a b` : `a ${word} b`);

  it.each([...KEYWORDS])("%s is a keyword where the grammar takes it", (word) => {
    expect(scopes(place(word)).get(word)).toMatch(/^(keyword|storage)\./);
  });

  it.each(["pub", "let", "var"])("%s is one before the rest is typed", (word) => {
    expect(scopes(word).get(word)).toMatch(/^storage\./);
  });

  // `pub` alone is never a name after a kind: the grammar has already taken it for the keyword.
  it.each([...KEYWORDS].filter((k) => k !== "pub"))("%s is a name where only a name can stand", (word) => {
    const text = `pub fn ${word}(${word}: Int) = a.${word};`;
    const found = tokenize(text).filter((t) => t.text === word);
    expect(found.map((t) => t.scopes.at(-1))).toEqual([
      "entity.name.function.slg",
      "variable.parameter.slg",
      "variable.other.property.slg",
    ]);
  });
});

it("the built-in types of libs/core have the colour of a core type", () => {
  // `Word` stands for u8 to i64 there.
  const types = [...read("libs/core/members.slg").matchAll(/^type ([A-Z]\w*)/gm)].map((m) => m[1] as string).filter((t) => t !== "Word");
  expect(types.length).toBeGreaterThan(10);
  expect(
    types.filter(
      (t) =>
        tokenize(`f(${t})`)
          .find((p) => p.text === t)
          ?.scopes.at(-1) !== "support.type.core.slg",
    ),
  ).toEqual([]);
});

describe("the limits README.md lists", () => {
  it.each([
    ["assert x == match then 1;", "match", /^keyword\./],
    ["in (a);", "in", /^keyword\./],
    ["let storage;", "let", /^storage\.type\.slg/],
    ["x = a elseb;", "elseb", /^entity\.name\.function\./],
    ["rule\nhold();", "hold", /^entity\.name\.function\.call\./],
    ["a.\nb;", "b", /^variable\.other\.readwrite\./],
    ["note cli(@pii command);", "command", /^variable\.other\.readwrite\./],
    ["note cli(\n  command);", "command", /^variable\.other\.readwrite\./],
    ["(0, 1)[m/s]", "m", /^variable\.other\.readwrite\./],
    ["type Result = A;\nf(Result);", "Result", /^support\.type\.core\./],
    ['@why("a {b}")', "b", /^variable\.other\.readwrite\./],
    ["e\u0301t = 1;", "e\u0301t", /^variable\.other\.readwrite\./],
    ["\u00bd = 1;", "\u00bd", /^invalid\./],
    ['url"https://x/{id}"', "https://x/{id}", /^string\./],
  ])("%s", (text, word, scope) => {
    const found = tokenize(text).findLast((t) => t.text === word);
    expect(found?.scopes.at(-1)).toMatch(scope);
  });
});
