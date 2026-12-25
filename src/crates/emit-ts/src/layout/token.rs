//! The words of a TypeScript text: names, literals, punctuation and comments, each with the line breaks before it.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A name or a keyword; `#x` too.
    Name,
    Number,
    /// `1n`: not a number to the layout.
    BigInt,
    Text,
    /// The literal text of a template between two `${}`; may be empty.
    Chunk,
    Punct,
    Comment,
    End,
}

#[derive(Clone, Copy, Debug)]
pub struct Token<'t> {
    pub kind: Kind,
    pub text: &'t str,
    /// Where it starts in the whole text.
    pub at: usize,
    /// Line breaks between the token before and this one.
    pub breaks: usize,
    /// For an opening bracket, the index of the token that closes it.
    pub close: usize,
}

impl Token<'_> {
    pub fn end(&self) -> usize {
        self.at + self.text.len()
    }
}

/// Longest first, so that `=>` is never read as `=`.
const PUNCT: &[&str] = &[
    "...", "===", "!==", "=>", "==", "!=", "<=", ">=", "&&", "||", "{", "}", "(", ")", "[", "]", "<", ">", "=", ":",
    ";", ",", ".", "?", "|", "!", "+", "-", "*", "/",
];

/// The tokens of `text`, the last of kind `End`; what is wrong, when it is not a text this printer writes.
pub fn tokens(text: &str) -> Result<Vec<Token<'_>>, String> {
    let mut lexer = Lexer { text, at: 0, out: Vec::new(), open: Vec::new() };
    lexer.run().map_err(|why| format!("line {}: {why}", line_of(text, lexer.at)))?;
    Ok(lexer.out)
}

/// The line `at` is on, from 1.
pub fn line_of(text: &str, at: usize) -> usize {
    text[..at.min(text.len())].matches('\n').count() + 1
}

/// The length of the number `text` starts with: `12n`, `0.5`, `1.5e-7`. The `.` of `xs[0].size` is no part of one.
fn number(text: &str) -> usize {
    let digits = |at: usize| {
        let rest = &text[at..];
        at + rest.find(|c: char| !c.is_ascii_alphanumeric() && c != '_').unwrap_or(rest.len())
    };
    let is_digit = |at: usize| text[at..].starts_with(|c: char| c.is_ascii_digit());
    let mut end = digits(0);
    if text[end..].starts_with('.') && is_digit(end + 1) {
        end = digits(end + 1);
    }
    if text[..end].ends_with('e') && text[end..].starts_with('-') && is_digit(end + 1) {
        end = digits(end + 1);
    }
    end
}

struct Lexer<'t> {
    text: &'t str,
    at: usize,
    out: Vec<Token<'t>>,
    /// Indices of the brackets still open.
    open: Vec<usize>,
}

impl<'t> Lexer<'t> {
    fn run(&mut self) -> Result<(), String> {
        loop {
            let rest = &self.text[self.at..];
            let blank = rest.len() - rest.trim_start_matches([' ', '\n']).len();
            let breaks = rest[..blank].matches('\n').count();
            self.at += blank;
            let rest = &rest[blank..];
            let Some(first) = rest.chars().next() else {
                self.push(Kind::End, 0, breaks);
                let Some(open) = self.open.pop() else { return Ok(()) };
                self.at = self.out[open].at;
                return Err(format!("`{}` is not closed", self.out[open].text));
            };
            if rest.starts_with("//") {
                self.push(Kind::Comment, rest.find('\n').unwrap_or(rest.len()), breaks);
            } else if rest.starts_with("/*") {
                let end = rest.find("*/").ok_or("a comment is not closed")?;
                self.push(Kind::Comment, end + 2, breaks);
            } else if first == '"' || first == '\'' {
                self.push(Kind::Text, quoted(rest, first).ok_or("a text is not closed")?, breaks);
            } else if first.is_ascii_digit() {
                let len = number(rest);
                let kind = if rest[..len].ends_with('n') { Kind::BigInt } else { Kind::Number };
                self.push(kind, len, breaks);
            } else if is_name(first) || first == '#' {
                let head = first.len_utf8();
                let len = rest[head..].find(|c| !is_name(c)).map_or(rest.len(), |n| n + head);
                self.push(Kind::Name, len, breaks);
            } else if first == '`' {
                self.push(Kind::Punct, 1, breaks);
                self.open.push(self.out.len() - 1);
                self.chunk()?;
            } else {
                let punct = PUNCT.iter().find(|p| rest.starts_with(**p));
                let punct = punct.ok_or_else(|| format!("`{first}` is not expected"))?;
                self.push(Kind::Punct, punct.len(), breaks);
                self.bracket(punct)?;
            }
        }
    }

    fn push(&mut self, kind: Kind, len: usize, breaks: usize) {
        let text = &self.text[self.at..self.at + len];
        self.out.push(Token { kind, text, at: self.at, breaks, close: 0 });
        self.at += len;
    }

    fn bracket(&mut self, punct: &str) -> Result<(), String> {
        if matches!(punct, "{" | "(" | "[") {
            self.open.push(self.out.len() - 1);
        } else if matches!(punct, "}" | ")" | "]") && self.close(punct)? == "${" {
            self.chunk()?;
        }
        Ok(())
    }

    /// Joins the last token to the bracket it closes; gives that bracket.
    fn close(&mut self, by: &str) -> Result<&'t str, String> {
        let open = self.open.pop().ok_or_else(|| format!("`{by}` closes nothing"))?;
        let bracket = self.out[open].text;
        if !matches!((bracket, by), ("{" | "${", "}") | ("(", ")") | ("[", "]") | ("`", "`")) {
            return Err(format!("`{bracket}` is closed by `{by}`"));
        }
        self.out[open].close = self.out.len() - 1;
        Ok(bracket)
    }

    /// The text of a template up to its next `${` or its end, and that token.
    fn chunk(&mut self) -> Result<(), String> {
        let rest = &self.text[self.at..];
        let mut escaped = false;
        for (i, c) in rest.char_indices() {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '`' {
                self.push(Kind::Chunk, i, 0);
                self.push(Kind::Punct, 1, 0);
                self.close("`")?;
                return Ok(());
            } else if rest[i..].starts_with("${") {
                self.push(Kind::Chunk, i, 0);
                self.push(Kind::Punct, 2, 0);
                self.open.push(self.out.len() - 1);
                return Ok(());
            }
        }
        Err("a template is not closed".into())
    }
}

fn is_name(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

/// The length of the quoted text at the start of `s`.
fn quoted(s: &str, quote: char) -> Option<usize> {
    let mut escaped = false;
    for (i, c) in s.char_indices().skip(1) {
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '\n' => return None,
            c if c == quote => return Some(i + 1),
            _ => {}
        }
    }
    None
}
