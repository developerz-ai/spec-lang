//! Random small edits to a program's texts: what an author changes between two runs, and what nobody would.

use spec_lang_syntax::lexer::lex;
use spec_lang_syntax::parser::parse_file;
use spec_lang_syntax::token::TokenKind;
use spec_lang_syntax::{FileId, Span};
use spec_lang_world::Rng;
use std::ops::Range;
use std::path::PathBuf;

pub use spec_lang_ir::Texts;

/// Tokens that may stand for one another without changing the shape of the text.
const KIN: &[&[&str]] = &[
    &["<", "<=", ">", ">=", "==", "!="],
    &["+", "-", "*"],
    &["and", "or", "implies"],
    &["true", "false"],
    &["all", "any"],
    &["first", "last"],
    &["min", "max"],
    &["filter", "map"],
    &["Int", "Text", "Bool"],
    &["insert", "remove", "push"],
];

/// One edit, picked at random. Most give a text that is no program; the caller finds out.
pub fn edit(rng: &mut Rng, texts: &Texts) -> Texts {
    let mut texts = texts.clone();
    let files: Vec<PathBuf> = texts.keys().cloned().collect();
    let Some(path) = rng.pick(&files).cloned() else { return texts };
    let text = texts[&path].clone();
    let words = tokens(&text);
    let decls = declarations(&text);
    let Some(word) = rng.pick(&words).cloned() else { return texts };
    let new = match rng.below(12) {
        0..3 => kin(rng, &text, &words),
        3 => number(rng, &text, &words),
        // Another token of the file in its place.
        4 => rng.pick(&words).map(|other| replaced(&text, word, &text[other.clone()])),
        5 => Some(replaced(&text, word, "")),
        6 => statement_gone(rng, &text),
        7 => rng.pick(&decls).map(|d| replaced(&text, d.clone(), "")),
        8 => swapped(rng, &text, &decls),
        9 => rng.pick(&decls).map(|d| doubled(&text, d.clone())),
        10 => rng.pick(DRAWN_ON).map(|more| format!("{text}\n{more}\n")),
        _ => {
            // A name, wherever the project has it.
            let (old, new) = (text[word].to_string(), format!("z{}", rng.below(3)));
            let is_name = old.chars().all(|c| c.is_alphanumeric() || c == '_') && !old.starts_with(char::is_numeric);
            if is_name {
                texts.values_mut().for_each(|t| *t = renamed(t, &old, &new));
            }
            None
        }
    };
    if let Some(new) = new {
        texts.insert(path, new);
    }
    texts
}

/// What a law draws on, and does not name.
const DRAWN_ON: &[&str] = &[
    "state extra: Int = 0;",
    "state extra: Map[1..=3, Bool];",
    "state extra: List[Text];",
    "state other: Bool = true;",
    "type Extra(n: Int, of: List[Extra]);",
    "rule extra_rule() = { }",
    "fn extra_fn(n: Int) -> Int = n;",
    "const extra_const: Int = 7;",
    "test extra_test = { assert 1 == 1; }",
];

fn kin(rng: &mut Rng, text: &str, words: &[Range<usize>]) -> Option<String> {
    let of = |w: &Range<usize>| KIN.iter().find(|kin| kin.contains(&&text[w.clone()]));
    let known: Vec<_> = words.iter().filter_map(|w| Some((w.clone(), of(w)?))).collect();
    let (word, kin) = rng.pick(&known)?.clone();
    Some(replaced(text, word, rng.pick(kin)?))
}

fn number(rng: &mut Rng, text: &str, words: &[Range<usize>]) -> Option<String> {
    let known: Vec<_> = words.iter().filter_map(|w| Some((w.clone(), text[w.clone()].parse::<i64>().ok()?))).collect();
    let (word, n) = rng.pick(&known)?.clone();
    // A number may grow at every step of a long walk, and be how often something is done.
    let more = if n.abs() < 1000 { n * 10 } else { n };
    let new = *rng.pick(&[n.saturating_add(1), n - 1, 0, 1, more])?;
    Some(replaced(text, word, &new.to_string()))
}

/// One statement or list item, up to its end, taken out.
fn statement_gone(rng: &mut Rng, text: &str) -> Option<String> {
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let ends: Vec<usize> = (0..lines.len()).filter(|i| lines[*i].trim_end().ends_with([';', ','])).collect();
    let gone = *rng.pick(&ends)?;
    Some(lines.iter().enumerate().filter(|(i, _)| *i != gone).map(|(_, l)| *l).collect())
}

fn swapped(rng: &mut Rng, text: &str, decls: &[Range<usize>]) -> Option<String> {
    let at = usize::try_from(rng.below(decls.len().checked_sub(1)? as u64)).ok()?;
    let (a, b) = (decls.get(at)?.clone(), decls.get(at + 1)?.clone());
    Some([&text[..a.start], &text[b.clone()], &text[a.end..b.start], &text[a], &text[b.end..]].concat())
}

/// The declaration once more under another name: its first word that is written twice or not, `add`, is `add_too`.
fn doubled(text: &str, d: Range<usize>) -> String {
    let copy = &text[d];
    let kinds = ["fn ", "rule ", "state ", "const ", "type ", "law ", "test "];
    let named = kinds.iter().filter_map(|k| Some((copy.find(k)?, k.len()))).min();
    let copy = named.map_or(copy.to_string(), |(at, len)| {
        let name = copy[at + len..].chars().take_while(|c| c.is_alphanumeric() || *c == '_').count();
        format!("{}_too{}", &copy[..at + len + name], &copy[at + len + name..])
    });
    format!("{text}\n{copy}\n")
}

fn renamed(text: &str, old: &str, new: &str) -> String {
    let mut out = text.to_string();
    for word in tokens(text).into_iter().rev().filter(|w| &text[w.clone()] == old) {
        out.replace_range(word, new);
    }
    out
}

fn replaced(text: &str, at: Range<usize>, new: &str) -> String {
    [&text[..at.start], new, &text[at.end..]].concat()
}

fn range(span: Span) -> Range<usize> {
    span.lo as usize..span.hi as usize
}

fn tokens(text: &str) -> Vec<Range<usize>> {
    lex(FileId(0), text).into_iter().filter(|t| t.kind != TokenKind::Eof).map(|t| range(t.span)).collect()
}

fn declarations(text: &str) -> Vec<Range<usize>> {
    parse_file(FileId(0), text).map(|f| f.decls.iter().map(|d| range(d.span)).collect()).unwrap_or_default()
}

/// Whether a `while` that makes a list longer is another one than in `first`. The step budget ends it when it has no end
/// of its own, but each step copies the list, so that takes hours.
pub fn grows_without_end(texts: &Texts, first: &Texts) -> bool {
    let known: Vec<&str> = first.values().flat_map(|t| loops(t)).collect();
    let grows = |l: &&str| l.contains(".push(") || l.contains(".line(");
    texts.values().flat_map(|t| loops(t)).filter(grows).any(|l| !known.contains(&l))
}

/// Each `while` of a text, up to the brace that closes it.
fn loops(text: &str) -> Vec<&str> {
    let end = |from: usize| {
        let mut depth = 0;
        let closes = |c: char| {
            depth += i32::from(c == '{') - i32::from(c == '}');
            c == '}' && depth == 0
        };
        text[from..].find(closes).map_or(text.len(), |at| from + at)
    };
    text.match_indices("while ").map(|(from, _)| &text[from..end(from)]).collect()
}
