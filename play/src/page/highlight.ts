// Colours for source text. It reads words, not the grammar: the interpreter says what is wrong, this says what is what.

export type TokenKind = "comment" | "text" | "number" | "note" | "word" | "type" | "plain";
export type Token = { kind: TokenKind; text: string };

const WORDS = new Set(
  (
    "app const event flow fn handler kind law note pub rule state task test type use " +
    "and assert band bor bxor else fail false foreign for if implies in let machine match mod mut not or own ref return shl shr then true var where while"
  ).split(" "),
);

const TOKEN = /(\/\/[^\n]*)|("(?:\\.|[^"\\\n])*"?)|(\b\d[\w.]*?(?=\.\.|\W|$))|(@[A-Za-z_][\w.]*)|([A-Za-z_]\w*)|([^\w"@/]+|.)/gs;

export function tokens(source: string): Token[] {
  const out: Token[] = [];
  for (const [text, comment, quoted, number, note, word] of source.matchAll(TOKEN)) {
    if (comment) out.push({ kind: "comment", text });
    else if (quoted) out.push({ kind: "text", text });
    else if (number) out.push({ kind: "number", text });
    else if (note) out.push({ kind: "note", text });
    else if (word) out.push({ kind: wordKind(word, out.at(-1)?.text.endsWith(".") ?? false), text });
    else out.push({ kind: "plain", text });
  }
  return out;
}

/** After a dot a word is a member, whatever it is elsewhere: `s.event`. */
function wordKind(word: string, member: boolean): TokenKind {
  if (/^[A-Z]/.test(word)) return "type";
  return WORDS.has(word) && !member ? "word" : "plain";
}

/** The tokens of each line, a token that spans lines cut at their ends. */
export function lines(source: string): Token[][] {
  const out: Token[][] = [[]];
  for (const token of tokens(source)) {
    for (const [i, text] of token.text.split("\n").entries()) {
      if (i > 0) out.push([]);
      if (text) out.at(-1)?.push({ kind: token.kind, text });
    }
  }
  return out;
}
