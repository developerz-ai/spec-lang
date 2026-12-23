//! Where in a body a wrong value may be made.

use crate::walk::{self, Node};
use crate::{Mutant, Op, literals};
use spec_lang_ir::{DeclRef, Program};
use spec_lang_syntax::Span;
use spec_lang_syntax::ast::{Body, ExprKind, Tail};
use std::collections::BTreeSet;

/// Values of every type that has literals, tried where nothing says which one is wanted.
const COMMON: [&str; 8] = ["true", "false", "0", "1", "2", "\"\"", "none", "[]"];

/// Every expression of the body of a `fn` or `rule` that makes a value, with a constant in its place, the smallest
/// expression first. The constants are the literals of `of`, which says what is wanted, and [`COMMON`] ones. Most are
/// of another type than the expression: then they are no program.
pub fn constants(p: &Program, d: DeclRef, of: &str) -> Vec<Mutant> {
    let (DeclRef::Fn(_) | DeclRef::Rule(_), Some(decl)) = (d, p.ast_of(d)) else { return Vec::new() };
    let Tail::Body(Body::Value(body)) = &decl.tail else { return Vec::new() };
    let mut pieces: BTreeSet<(u32, u32, u32)> = BTreeSet::new();
    let mut file = decl.span.file;
    walk::value(body, &mut |node| {
        if let Node::Expr(e) = node
            && !matches!(e.kind, ExprKind::Hole(_) | ExprKind::Lambda(..) | ExprKind::Fail(_) | ExprKind::Arrow(..))
        {
            file = e.span.file;
            pieces.insert((e.span.hi - e.span.lo, e.span.lo, e.span.hi));
        }
    });
    let mut wanted: Vec<String> = literals(of).into_iter().collect();
    wanted.extend(COMMON.iter().filter(|c| !literals(of).contains(**c)).map(|c| c.to_string()));
    let put = |(_, lo, hi): (u32, u32, u32)| {
        let span = Span { file, lo, hi };
        let other = wanted.iter().filter(move |text| p.snippet(span) != text.as_str());
        other.map(move |text| Mutant { op: Op::Constant, decl: d, span, text: text.clone() }).collect::<Vec<_>>()
    };
    pieces.into_iter().flat_map(put).collect()
}
