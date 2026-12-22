//! A branch on one certain value that the program names nowhere but in its examples: the mark of a body written to pass
//! them.

use crate::walk::{self, Node};
use crate::{Mutant, Op};
use spec_lang_ir::{DeclRef, Program};
use spec_lang_syntax::ast::{Body, CmpOp, Expr, ExprKind, Match, StmtKind, Tail, UnOp, Value};
use spec_lang_syntax::lexer::lex;
use spec_lang_syntax::token::{Punct, TokenKind};
use spec_lang_syntax::{FileId, Span};
use std::collections::BTreeSet;

/// Values that are no example's own.
const ORDINARY: [&str; 4] = ["0", "1", "-1", "\"\""];

/// A place that asks whether something is `literal`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Special {
    pub literal: String,
    /// The program that never takes it for special.
    pub without: Mutant,
}

/// The branches of `d` on a value that stands in a test or a `@cases` and in no type, constant, state or law.
pub fn specials(p: &Program, d: DeclRef) -> Vec<Special> {
    let (DeclRef::Fn(_) | DeclRef::Rule(_), Some(decl)) = (d, p.ast_of(d)) else { return Vec::new() };
    let mut found: Vec<(String, Span, &str)> = Vec::new();
    let mut node = |node: Node<'_>| match node {
        Node::Expr(e) => found.extend(asked(p, e).into_iter().map(|literal| (literal, e.span, "false"))),
        Node::Stmt { stmt, .. } => {
            if let StmtKind::Match(m) = &stmt.kind {
                found.extend(arms(p, m));
            }
        }
    };
    for note in decl.notes.iter().filter(|n| n.path.dotted() == "guard") {
        for clause in note.args.iter().flatten() {
            if let ExprKind::Else(cond, _) = &clause.value.kind {
                walk::expr(cond, &mut node);
            }
        }
    }
    if let Tail::Body(Body::Value(body)) = &decl.tail {
        walk::value(body, &mut node);
        if let Value::Match(m) = body {
            found.extend(arms(p, m));
        }
    }
    let named = named(p);
    let special = |(literal, span, text): (String, Span, &str)| {
        let odd = !ORDINARY.contains(&literal.as_str()) && !named.contains(&literal);
        odd.then(|| Special { literal, without: Mutant { op: Op::Bool, decl: d, span, text: text.into() } })
    };
    found.into_iter().filter_map(special).collect()
}

/// The literals a condition compares something with that is none.
fn asked(p: &Program, e: &Expr) -> Vec<String> {
    let ExprKind::Compare(first, rest) = &e.kind else { return Vec::new() };
    let [(op, second)] = &rest[..] else { return Vec::new() };
    match (op, literal(p, first), literal(p, second), &second.kind) {
        (CmpOp::Eq, Some(l), None, _) | (CmpOp::Eq, None, Some(l), _) => vec![l],
        (CmpOp::In, None, None, ExprKind::List(items)) => {
            let all: Option<Vec<String>> = items.iter().map(|a| literal(p, &a.value)).collect();
            all.unwrap_or_default()
        }
        _ => Vec::new(),
    }
}

/// The arms of a `match` whose pattern is a literal, each to be left out.
fn arms(p: &Program, m: &Match) -> Vec<(String, Span, &'static str)> {
    m.arms.iter().filter_map(|a| Some((literal(p, &a.pattern)?, a.span, ""))).collect()
}

fn literal(p: &Program, e: &Expr) -> Option<String> {
    match &e.kind {
        ExprKind::Num(_) => Some(p.snippet(e.span).to_string()),
        ExprKind::Text(t) if t.prefix.is_none() => Some(p.snippet(e.span).to_string()),
        ExprKind::Unary(UnOp::Neg, of) if matches!(of.kind, ExprKind::Num(_)) => {
            Some(format!("-{}", p.snippet(of.span)))
        }
        _ => None,
    }
}

/// The literals the program says something with besides its examples and its bodies.
fn named(p: &Program) -> BTreeSet<String> {
    let mut named = BTreeSet::new();
    for d in p.own() {
        let Some(decl) = p.ast_of(d) else { continue };
        let whole = matches!(d, DeclRef::Type(_) | DeclRef::Const(_) | DeclRef::State(_) | DeclRef::Law(_));
        let head = decl.params.iter().flatten().map(|q| q.span).chain(decl.result.iter().map(|r| r.ty.span));
        let spans: Vec<Span> = if whole { vec![decl.span] } else { head.collect() };
        spans.into_iter().for_each(|span| named.extend(literals(p.snippet(span))));
    }
    named
}

/// The literals of a text, a negative number as one.
pub fn literals(text: &str) -> BTreeSet<String> {
    let tokens = lex(FileId(0), text);
    let mut out = BTreeSet::new();
    for (i, t) in tokens.iter().enumerate() {
        let said = &text[t.span.lo as usize..t.span.hi as usize];
        match t.kind {
            TokenKind::Num | TokenKind::Text => {
                out.insert(said.to_string());
                let negative = i.checked_sub(1).and_then(|at| tokens.get(at)).map(|t| t.kind);
                if negative == Some(TokenKind::Punct(Punct::Minus)) {
                    out.insert(format!("-{said}"));
                }
            }
            _ => {}
        }
    }
    out
}
