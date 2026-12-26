//! Tokens. What a word is does not depend on where it stands: one of [`RESERVED`] is that word of the grammar everywhere,
//! and any other is a name.

use crate::span::Span;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenKind {
    /// `NAME`, or a word of [`RESERVED`].
    Word,
    /// `NUM`, with its unit suffix.
    Num,
    /// `TEXT`, with its optional lower-case prefix and both quotes.
    Text,
    Punct(Punct),
    /// Text no terminal matches. Kept as a token, not raised: the parser names the first error it reaches.
    Error(LexError),
    Eof,
}

/// The words of the grammar. None of them is a name.
pub const RESERVED: [&str; 32] = [
    "and", "assert", "band", "bor", "bxor", "else", "fail", "false", "for", "foreign", "if", "implies", "in", "let",
    "machine", "match", "mod", "mut", "not", "or", "own", "pub", "ref", "return", "shl", "shr", "then", "true", "use",
    "var", "where", "while",
];

pub fn is_reserved(word: &str) -> bool {
    RESERVED.binary_search(&word).is_ok()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LexError {
    UnexpectedChar,
    UnterminatedText,
}

/// Every symbol terminal of the grammar. Unicode spellings map to the same
/// variant as their ASCII form; [`Punct::Sym`] keeps which one was written
/// only where the AST needs it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Punct {
    LParen,
    RParen,
    LBracket,
    RBracket,
    LBrace,
    RBrace,
    Comma,
    Semi,
    Colon,
    Dot,
    Eq,
    FatArrow,
    /// `->` or `→`.
    Arrow,
    At,
    Question,
    Bar,
    Caret,
    Sup2,
    Sup3,
    Plus,
    Minus,
    /// `*` or `×`.
    Star,
    /// `/` or `÷`.
    Slash,
    PlusMinus,
    RangeIncl,
    RangeExcl,
    EqEq,
    /// `!=` or `≠`.
    NotEq,
    /// `<=` or `≤`.
    Le,
    /// `>=` or `≥`.
    Ge,
    Lt,
    Gt,
    /// `∈`, the symbol spelling of `in`.
    Elem,
    /// `∧`.
    AndSym,
    /// `∨`.
    OrSym,
    /// `¬`.
    NotSym,
    /// `⇒`.
    ImpliesSym,
}

impl Punct {
    /// The ASCII spelling the formatter prints.
    pub fn ascii(self) -> &'static str {
        use Punct::*;
        match self {
            LParen => "(",
            RParen => ")",
            LBracket => "[",
            RBracket => "]",
            LBrace => "{",
            RBrace => "}",
            Comma => ",",
            Semi => ";",
            Colon => ":",
            Dot => ".",
            Eq => "=",
            FatArrow => "=>",
            Arrow => "->",
            At => "@",
            Question => "?",
            Bar => "|",
            Caret => "^",
            Sup2 => "²",
            Sup3 => "³",
            Plus => "+",
            Minus => "-",
            Star => "*",
            Slash => "/",
            PlusMinus => "±",
            RangeIncl => "..=",
            RangeExcl => "..<",
            EqEq => "==",
            NotEq => "!=",
            Le => "<=",
            Ge => ">=",
            Lt => "<",
            Gt => ">",
            Elem => "in",
            AndSym => "and",
            OrSym => "or",
            NotSym => "not",
            ImpliesSym => "implies",
        }
    }
}

/// `5µs` and `5us` are one number. Unicode has two micro signs.
pub(crate) fn ascii_unit(number: &str) -> String {
    number.replace(['µ', 'μ'], "u")
}

/// Symbol spellings, longest first so that a prefix never wins.
pub(crate) const PUNCTS: &[(&str, Punct)] = &[
    ("..=", Punct::RangeIncl),
    ("..<", Punct::RangeExcl),
    ("->", Punct::Arrow),
    ("=>", Punct::FatArrow),
    ("==", Punct::EqEq),
    ("!=", Punct::NotEq),
    ("<=", Punct::Le),
    (">=", Punct::Ge),
    ("(", Punct::LParen),
    (")", Punct::RParen),
    ("[", Punct::LBracket),
    ("]", Punct::RBracket),
    ("{", Punct::LBrace),
    ("}", Punct::RBrace),
    (",", Punct::Comma),
    (";", Punct::Semi),
    (":", Punct::Colon),
    (".", Punct::Dot),
    ("=", Punct::Eq),
    ("@", Punct::At),
    ("?", Punct::Question),
    ("|", Punct::Bar),
    ("^", Punct::Caret),
    ("²", Punct::Sup2),
    ("³", Punct::Sup3),
    ("+", Punct::Plus),
    ("-", Punct::Minus),
    ("*", Punct::Star),
    ("×", Punct::Star),
    ("/", Punct::Slash),
    ("÷", Punct::Slash),
    ("±", Punct::PlusMinus),
    ("<", Punct::Lt),
    (">", Punct::Gt),
    ("≠", Punct::NotEq),
    ("≤", Punct::Le),
    ("≥", Punct::Ge),
    ("→", Punct::Arrow),
    ("∈", Punct::Elem),
    ("∧", Punct::AndSym),
    ("∨", Punct::OrSym),
    ("¬", Punct::NotSym),
    ("⇒", Punct::ImpliesSym),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn the_reserved_words_are_those_of_the_grammar_and_of_the_card() {
        let grammar = include_str!("../../../../docs/idea/25-grammar.md");
        let (_, grammar) = grammar.split_once("```text\n").unwrap();
        let (grammar, _) = grammar.split_once("\n```").unwrap();
        let word = |w: &str| w.len() > 1 && w.bytes().all(|b| b.is_ascii_lowercase());
        let found: BTreeSet<&str> = grammar.split('"').skip(1).step_by(2).filter(|w| word(w)).collect();
        assert_eq!(found.into_iter().collect::<Vec<_>>(), RESERVED);
        assert!(include_str!("../../../../docs/idea/01-language-card.md").contains(&RESERVED.join(" ")));
        assert!(RESERVED.into_iter().all(is_reserved) && !is_reserved("elseb"));
    }
}
