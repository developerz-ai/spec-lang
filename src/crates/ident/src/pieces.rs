//! What the lexemes of a declaration say: without white space and comments,
//! in ASCII, and each word taken for what it means.

use crate::lexed::Lexed;
use crate::scope::{Meaning, Scope};
use spec_lang_ir::*;
use spec_lang_syntax::lexer::lex_from;
use spec_lang_syntax::token::{Punct, Token, TokenKind};
use spec_lang_syntax::{FileId, Span};
use std::borrow::Cow;
use std::collections::BTreeMap;

/// A lexeme, or what stands for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Piece<'p> {
    /// As written, in ASCII.
    Text(Cow<'p, str>),
    /// The local that the declaration names as its nth, from 0.
    Local(usize),
    Decl(DeclRef),
    Variant(TypeId, &'p str),
    Module(ModuleId),
    /// Something of this library: what it means is in the library's files.
    Library(&'p str),
}

/// What tells the meaning of a word: the program's record of it, else the scope of its module.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Context<'p> {
    pub(crate) names: &'p [NameUse],
    pub(crate) scope: &'p Scope<'p>,
}

impl<'p> Context<'p> {
    fn recorded(&self, file: FileId, lo: u32) -> Option<&'p NameTarget> {
        let at = self.names.binary_search_by_key(&(file, lo), |n| (n.span.file, n.span.lo)).ok()?;
        Some(&self.names[at].to)
    }
}

/// Every word the grammar has a use for. Behind one of them a `(` may open a value.
const KEYWORDS: [&str; 30] = [
    "and", "assert", "band", "bor", "bxor", "else", "fail", "for", "foreign", "if", "implies", "in", "let", "machine",
    "match", "mod", "mut", "not", "or", "own", "pub", "ref", "return", "shl", "shr", "then", "use", "var", "where",
    "while",
];

/// An open bracket.
#[derive(Default)]
struct Group {
    /// `f(...)`, `rule add(...)`, `@note(...)`.
    arguments: bool,
    /// A comma has stood in it.
    comma: bool,
}

/// What stands around a word.
#[derive(Clone, Copy)]
struct Place {
    after_dot: bool,
    before_dot: bool,
    before_colon: bool,
    in_hole: bool,
    /// The name of a note of the language: `@fails` is no test called `fails`. Any other note is recorded.
    in_note: bool,
    in_head: bool,
    /// Behind the word of its kind, `law unique`: what is declared there, which names nothing else.
    is_declared: bool,
}

/// Reads ranges of one declaration, one after the other, into pieces.
pub(crate) struct Reader<'l, 'p> {
    lexed: &'l Lexed<'p>,
    cx: &'l Context<'p>,
    /// Each local seen so far, by where it is bound, and its number.
    locals: BTreeMap<(u32, u32), usize>,
    pub(crate) out: Vec<Piece<'p>>,
}

impl<'l, 'p> Reader<'l, 'p> {
    pub(crate) fn new(lexed: &'l Lexed<'p>, cx: &'l Context<'p>) -> Self {
        Reader { lexed, cx, locals: BTreeMap::new(), out: Vec::new() }
    }

    pub(crate) fn read(&mut self, range: std::ops::Range<usize>) {
        let in_head = range == self.lexed.head;
        let lexed = self.lexed;
        self.tokens(&lexed.toks[range], in_head);
    }

    fn tokens(&mut self, toks: &[Token], in_head: bool) {
        // The brackets open here, the innermost last; the first stands for none.
        let mut open = vec![Group::default()];
        let mut at = 0;
        while let Some(t) = toks.get(at) {
            let is =
                |i: Option<usize>, p: Punct| i.and_then(|i| toks.get(i)).is_some_and(|t| t.kind == TokenKind::Punct(p));
            let place = Place {
                after_dot: is(at.checked_sub(1), Punct::Dot),
                before_dot: is(Some(at + 1), Punct::Dot),
                before_colon: is(Some(at + 1), Punct::Colon),
                in_note: is(at.checked_sub(1), Punct::At),
                in_hole: matches!(&toks[..at], [before @ .., mark]
                    if mark.kind == TokenKind::Punct(Punct::Question) && !self.is_whole(before)),
                in_head,
                is_declared: matches!(&toks[..at], [.., kind] if kind.kind == TokenKind::Word
                    && !KEYWORDS.contains(&self.lexed.text(kind.span))),
            };
            match t.kind {
                TokenKind::Word => {
                    // The module in `board.add` says where to look: its dot goes with it.
                    at += usize::from(self.word(t.span, place));
                }
                TokenKind::Text => self.text(t.span, in_head),
                // `5µs` and `5us` are one number, and Unicode has two micro signs.
                TokenKind::Num => self.push(match self.lexed.text(t.span) {
                    text if text.is_ascii() => text.into(),
                    text => text.replace(['µ', 'μ'], "u").into(),
                }),
                TokenKind::Punct(Punct::Comma) => {
                    let group = open.last_mut().map(std::mem::take).unwrap_or_default();
                    // After a last item a comma says nothing, but in `(a,)`, a tuple of one.
                    let last = is(Some(at + 1), Punct::RBracket)
                        || is(Some(at + 1), Punct::RParen) && (group.arguments || group.comma);
                    if !last {
                        self.push(Punct::Comma.ascii().into());
                    }
                    if let Some(top) = open.last_mut() {
                        *top = Group { comma: true, ..group };
                    }
                }
                TokenKind::Punct(p) => {
                    match p {
                        Punct::LParen => open.push(Group { arguments: self.is_whole(&toks[..at]), comma: false }),
                        Punct::LBracket | Punct::LBrace => open.push(Group::default()),
                        Punct::RParen | Punct::RBracket | Punct::RBrace => {
                            open.pop();
                        }
                        _ => {}
                    }
                    self.push(p.ascii().into());
                }
                TokenKind::Error(_) | TokenKind::Eof => self.push(self.lexed.text(t.span).into()),
            }
            at += 1;
        }
    }

    /// Whether these lexemes end in a name, a value or a type. Behind one, `(` opens arguments or parameters and `?`
    /// makes a type optional; anywhere else, `(` opens a value and `?` a hole.
    fn is_whole(&self, before: &[Token]) -> bool {
        match before {
            [.., dot, name] if dot.kind == TokenKind::Punct(Punct::Dot) => name.kind == TokenKind::Word,
            [.., t] => match t.kind {
                TokenKind::Word => !KEYWORDS.contains(&self.lexed.text(t.span)),
                TokenKind::Num => true,
                TokenKind::Punct(p) => matches!(p, Punct::RParen | Punct::RBracket),
                _ => false,
            },
            [] => false,
        }
    }

    fn push(&mut self, text: Cow<'p, str>) {
        self.out.push(Piece::Text(text));
    }

    /// One word. True when the dot after it is said with it.
    fn word(&mut self, span: Span, place: Place) -> bool {
        let p = self.lexed.p;
        let text = self.lexed.text(span);
        match self.cx.recorded(span.file, span.lo) {
            Some(NameTarget::Module(_)) if place.before_dot => return true,
            Some(NameTarget::Module(m)) => self.out.push(Piece::Module(*m)),
            Some(NameTarget::Decl(d)) if p.is_word(*d) => {
                self.push(text.into());
                self.out.push(Piece::Library(p.declared_by(p.info(*d))));
            }
            Some(NameTarget::Decl(d)) => self.out.push(Piece::Decl(*d)),
            Some(NameTarget::Variant(t, _)) if p.is_word(DeclRef::Type(*t)) => {
                self.push(text.into());
                self.out.push(Piece::Library(p.declared_by(&p.ty(*t).info)));
            }
            Some(NameTarget::Variant(t, tag)) => self.out.push(self.variant(*t, *tag, text)),
            Some(NameTarget::Local(bound)) => {
                // Callers and traces name a parameter: where it is declared, its name counts.
                if place.in_head && place.before_colon {
                    self.push(text.into());
                }
                let next = self.locals.len();
                let n = *self.locals.entry((bound.lo, bound.hi)).or_insert(next);
                self.out.push(Piece::Local(n));
            }
            // Its handler, the word before it, says which library.
            Some(NameTarget::Op(_)) => self.push(text.into()),
            None => {
                self.push(text.into());
                // `x.name`, `name:`, `?name` and `law name` never name what a module declares.
                let inside = place.after_dot || place.before_colon || place.in_hole || place.in_note;
                if !inside && place.is_declared {
                    self.behind_keyword(text);
                } else if !inside {
                    self.meanings(text);
                }
            }
        }
        false
    }

    /// All a word that nobody recorded could mean. `elseb` is `else b` where no name can stand, which only the
    /// parser knows, so the rest of such a word counts too.
    fn meanings(&mut self, word: &str) {
        if word.is_empty() {
            return;
        }
        self.out.extend(self.cx.scope.meanings(word).iter().map(|m| match *m {
            Meaning::Decl(d) => Piece::Decl(d),
            Meaning::Variant(t, name) => Piece::Variant(t, name),
            Meaning::Module(m) => Piece::Module(m),
            Meaning::Library(name) => Piece::Library(name),
        }));
        self.behind_keyword(word);
    }

    fn behind_keyword(&mut self, word: &str) {
        KEYWORDS.iter().filter_map(|k| word.strip_prefix(k)).for_each(|rest| self.meanings(rest));
    }

    /// A variant by the name its type gives it.
    fn variant(&self, t: TypeId, tag: u32, written: &'p str) -> Piece<'p> {
        let name = match &self.lexed.p.ty(t).def {
            TypeDef::Sum(variants) => variants.get(tag as usize).map(|v| v.name.as_str()),
            _ => None,
        };
        Piece::Variant(t, name.unwrap_or(written))
    }

    /// `"hi {name}"`: the text around each interpolation, with the braces, and the lexemes in it.
    fn text(&mut self, span: Span, in_head: bool) {
        let whole = self.lexed.text(span);
        let quote = whole.find('"').unwrap_or(0);
        // `else"{n}"` is a keyword and a text. A text with another prefix, `re"a{2}"`, has a syntax of its own.
        let plain = quote == 0 || KEYWORDS.contains(&&whole[..quote]);
        let mut from = 0;
        let mut at = quote;
        while plain && at < whole.len() {
            let rest = &whole[at..];
            let close = if rest.starts_with('{') { rest.find('}') } else { None };
            at += match (close, rest.chars().next()) {
                (Some(close), _) => {
                    self.push(whole[from..=at].into());
                    let file_at = |i: usize| span.lo as usize + i;
                    let head = self.lexed.src.get(..file_at(at + close)).unwrap_or("");
                    let mut inside = lex_from(self.lexed.file, head, file_at(at + 1));
                    inside.retain(|t| t.kind != TokenKind::Eof);
                    self.tokens(&inside, in_head);
                    from = at + close;
                    close
                }
                (None, Some('\\')) => escape(rest).map_or(2, |(_, len)| len),
                (None, c) => c.map_or(1, char::len_utf8),
            };
        }
        self.push(whole[from..].into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};

    #[test]
    fn the_keywords_are_those_of_the_grammar() {
        let grammar = include_str!("../../../../docs/idea/25-grammar.md");
        let (_, grammar) = grammar.split_once("```text\n").unwrap();
        let (grammar, _) = grammar.split_once("\n```").unwrap();
        let word = |w: &str| w.len() > 1 && w.bytes().all(|b| b.is_ascii_lowercase());
        // `"use"` in a rule, `/in\b|...` in a terminal.
        let rules = grammar.split('"').skip(1).step_by(2);
        let terminals = grammar.split('/').filter_map(|t| Some(t.split_once("\\b")?.0));
        let found: BTreeSet<&str> = rules.chain(terminals).filter(|w| word(w)).collect();
        assert_eq!(found, KEYWORDS.into());
    }

    /// Every program of the corpus and of the proofs of concept.
    fn programs() -> impl Iterator<Item = (PathBuf, Program)> {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let corpus = std::fs::read_dir(repo.join("src/corpus")).unwrap().map(|e| e.unwrap().path());
        let pocs = ["pocs/todo-app/src", "pocs/platformer/src"].map(|d| repo.join(d));
        corpus.filter(|d| d.is_dir()).chain(pocs).map(|dir| {
            let p = load_project(&dir).unwrap();
            (dir, p)
        })
    }

    /// The scope adds nothing to what is recorded. Name resolution that forgets to record a word shows here.
    #[test]
    fn no_word_is_left_to_the_scope() {
        let mut decls = 0;
        for (dir, p) in programs() {
            for m in p.modules.iter().skip(1) {
                let (scope, nothing) = (Scope::of(&p, m), Scope::default());
                for &d in &m.decls {
                    let lexed = Lexed::of(&p, d);
                    let with = |scope| lexed.but(&["why"], &Context { names: &p.names, scope });
                    assert_eq!(with(&scope), with(&nothing), "{}: {}", dir.display(), p.qualified(p.info(d)));
                    decls += 1;
                }
            }
        }
        assert!(decls > 500, "only {decls} declarations");
    }

    /// The pieces of a declaration say its whole text again, but for commas and its `@why`.
    #[test]
    fn nothing_is_lost_but_a_comma() {
        let mut decls = 0;
        for (dir, p) in programs() {
            for m in p.modules.iter().skip(1) {
                let scope = Scope::of(&p, m);
                for &d in &m.decls {
                    let lexed = Lexed::of(&p, d);
                    let said = lexed.but(&["why"], &Context { names: &[], scope: &scope }).into_iter();
                    let said: String =
                        said.filter_map(|x| if let Piece::Text(text) = x { Some(text) } else { None }).collect();
                    let why: String = lexed.why().collect();
                    let written: String = lexed
                        .toks
                        .iter()
                        .map(|t| match t.kind {
                            TokenKind::Punct(p) => p.ascii(),
                            _ => lexed.text(t.span),
                        })
                        .collect();
                    let flat = |text: &str| text.replace([',', ' '], "");
                    assert_eq!(flat(&said), flat(&written.replacen(&why, "", 1)), "{}", dir.display());
                    decls += 1;
                }
            }
        }
        assert!(decls > 500, "only {decls} declarations");
    }
}
