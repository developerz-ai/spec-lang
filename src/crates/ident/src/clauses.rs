//! What the notes of a declaration say, a clause at a time: which of them two programs have both.

use crate::hash::Parts;
use crate::index::Identities;
use crate::lexed::Lexed;
use crate::pieces::{Context, Reader};
use crate::scope::Scope;
use crate::{Hash, Index};
use spec_lang_ir::{DeclRef, Program};
use spec_lang_syntax::Span;
use spec_lang_syntax::token::{Punct, TokenKind};
use std::ops::Range;

/// The notes that say several things, one behind each comma.
const LISTS: [&str; 8] = ["access", "cases", "fails", "given", "guard", "post", "pre", "uses"];

/// `until > now() else Late` of a `@guard`; a note that says one thing, whole.
#[derive(Clone, Debug)]
pub struct Clause {
    /// `guard`.
    pub note: String,
    pub span: Span,
    /// Each parameter in it taken for its place, and for its name.
    says: [Hash; 2],
}

impl Clause {
    /// Whether a clause of another program, or of this one, says this: also of a declaration whose parameters are called
    /// otherwise, or that has one more before them.
    pub fn is_said_by(&self, other: &Clause) -> bool {
        self.note == other.note && self.says.iter().zip(&other.says).any(|(a, b)| a == b)
    }
}

impl Index {
    /// The clauses of `d`, a declaration of the program `p` that this is of, in the order written.
    pub fn clauses(&self, p: &Program, d: DeclRef) -> Vec<Clause> {
        let ids = Identities::known(p, self);
        let scope = Scope::of(p, p.module(p.info(d).module));
        let cx = Context { names: &p.names, of_language: &p.of_language, scope: &scope };
        let lexed = Lexed::of(p, d);
        let mut out = Vec::new();
        for (note, at) in lexed.notes() {
            for range in ranges(&lexed, note, at.clone()) {
                let (Some(first), Some(last)) = (lexed.toks.get(range.start), lexed.toks.get(range.end - 1)) else {
                    continue;
                };
                let says = [false, true].map(|by_name| {
                    let mut reader = Reader::new(&lexed, &cx).by_name(by_name);
                    // It binds the parameters, in their order.
                    reader.read(lexed.head.clone());
                    reader.out.clear();
                    reader.read(range.clone());
                    let parts: Parts = ids.encode(&reader.out, d);
                    parts.hash()
                });
                out.push(Clause { note: note.clone(), span: Span { hi: last.span.hi, ..first.span }, says });
            }
        }
        out
    }
}

/// Where each clause of a note is among the lexemes.
fn ranges(lexed: &Lexed<'_>, note: &str, at: Range<usize>) -> Vec<Range<usize>> {
    let open = lexed.toks[at.clone()].iter().position(|t| t.kind == TokenKind::Punct(Punct::LParen));
    let Some(open) = open.filter(|_| LISTS.contains(&note)) else { return vec![at] };
    let (first, end) = (at.start + open + 1, at.end - 1);
    let (mut out, mut from, mut depth) = (Vec::new(), first, 0usize);
    for (i, tok) in lexed.toks.iter().enumerate().take(end).skip(first) {
        match tok.kind {
            TokenKind::Punct(Punct::LParen | Punct::LBracket | Punct::LBrace) => depth += 1,
            TokenKind::Punct(Punct::RParen | Punct::RBracket | Punct::RBrace) => depth = depth.saturating_sub(1),
            TokenKind::Punct(Punct::Comma) if depth == 0 => {
                out.push(from..i);
                from = i + 1;
            }
            _ => {}
        }
    }
    out.push(from..end);
    out.retain(|range| !range.is_empty());
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Moves;
    use spec_lang_ir::load_sources;

    /// Which clauses of `f` in the first program the second one has not, and the other way round.
    fn differ(before: &str, after: &str) -> [Vec<String>; 2] {
        let of = |text: &str| {
            let p = load_sources(vec![("m".into(), "m.slg".into(), text.into())]).unwrap();
            let index = Index::of(&p, &Moves::default());
            let d = p.own().find(|d| p.info(*d).name == "f").unwrap();
            let clauses = index.clauses(&p, d);
            clauses.into_iter().map(|c| (p.snippet(c.span).to_string(), c)).collect::<Vec<_>>()
        };
        let both = [of(before), of(after)];
        [0, 1].map(|i| {
            let other = &both[1 - i];
            let alone = both[i].iter().filter(|(_, c)| !other.iter().any(|(_, x)| c.is_said_by(x)));
            alone.map(|(text, _)| text.clone()).collect()
        })
    }

    #[test]
    fn a_clause_is_known_again_unless_it_says_something_else() {
        let f = |notes: &str, head: &str| format!("state n: Int = 0;\n{notes}\nrule f({head}) = {{ n = a; }}\n");
        let guard = "@guard(a > b else Less, n < 9 else Full)";
        let same = f(guard, "a: Int, b: Int");
        let none = [Vec::<String>::new(), Vec::new()];
        assert_eq!(differ(&same, &f("@guard(a>b else Less)\n@guard(n < 9 else Full)", "a: Int, b: Int")), none);
        assert_eq!(differ(&same, &f(guard, "a: Int, b: Int, c: Int")), none);
        assert_eq!(differ(&same, &f(guard, "c: Int, a: Int, b: Int")), none, "by their names");
        let renamed = same.replace("a: Int", "x: Int").replace("a > b", "x > b").replace("n = a", "n = x");
        assert_eq!(differ(&same, &renamed), none, "by their places");
        let turned = f("@guard(b > a else Less, n < 9 else Full)", "a: Int, b: Int");
        assert_eq!(differ(&same, &turned), [vec!["a > b else Less".to_string()], vec!["b > a else Less".to_string()]]);
        assert_eq!(
            differ(&same, &f("@guard(a > b else Less)", "a: Int, b: Int")),
            [vec!["n < 9 else Full".to_string()], vec![]]
        );
    }
}
