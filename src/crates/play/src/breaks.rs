//! Small wrong edits to a program, one at a time: does a check catch them?
//!
//! | Edit | In |
//! |---|---|
//! | a clause of `@guard` or `@access` is gone | a rule |
//! | a statement is gone | the body of a rule |
//! | an operator is its neighbour: `<` for `<=`, `-` for `+`, `!=` for `==`, `or` for `and` | a rule or a `fn`, its guards included |
//!
//! Only edits after which the program still loads and checks are given: one
//! the compiler refuses says nothing about the tests.

use crate::session::{Source, load};
use crate::shape::{arr, place};
use spec_lang_ir::visit::walk_expr;
use spec_lang_ir::*;
use spec_lang_syntax::Span;
use spec_lang_wire::{Json, Object};

/// One wrong edit: what it does, and the text it replaces.
struct Break {
    decl: String,
    does: String,
    span: Span,
    text: &'static str,
}

/// `[{decl, does, edits: [{place, text}]}]`: every edit, the kinds taking turns so that the first few differ.
pub fn breaks(sources: &[Source]) -> Json {
    let Ok(p) = load(sources) else { return Json::Arr(Vec::new()) };
    let mut kinds = [guards(&p), statements(&p), operators(&p)].map(Vec::into_iter);
    let mut turns = Vec::new();
    loop {
        let round: Vec<Break> = kinds.iter_mut().filter_map(Iterator::next).collect();
        if round.is_empty() {
            break;
        }
        turns.extend(round);
    }
    arr(turns.into_iter().filter(|b| still_a_program(&p, sources, b)), |b| {
        let edit = Object::new().set("place", place(&p.sources, b.span)).set("text", b.text);
        Object::new().set("decl", b.decl).set("does", b.does).set("edits", vec![edit])
    })
}

/// Whether the program loads and checks after the edit.
fn still_a_program(p: &Program, sources: &[Source], b: &Break) -> bool {
    let Some(file) = p.sources.get(b.span.file) else { return false };
    let mut edited = sources.to_vec();
    for (path, text) in &mut edited {
        if *path == file.path {
            text.replace_range(b.span.lo as usize..b.span.hi as usize, b.text);
        }
    }
    load(&edited).is_ok_and(|p| spec_lang_check::check(p).is_ok())
}

/// The program's own rules, not those of a library.
fn rules(p: &Program) -> impl Iterator<Item = &RuleDecl> {
    p.rules.iter().filter(|r| p.module(r.info.module).library.is_none())
}

fn guards(p: &Program) -> Vec<Break> {
    let of = |r: &RuleDecl| -> Vec<Break> {
        let gone = |(note, g): (&str, &Guard)| Break {
            decl: p.qualified(&r.info),
            does: format!("the {note} `{}` is gone", one_line(p.snippet(g.span))),
            span: whole_clause(p, g.span),
            text: "",
        };
        r.clauses().map(gone).collect()
    };
    rules(p).flat_map(of).collect()
}

/// The clause with its comma, or with its whole note when it is the only one in it.
fn whole_clause(p: &Program, clause: Span) -> Span {
    let Some(file) = p.sources.get(clause.file) else { return clause };
    let (before, after) = (&file.text[..clause.lo as usize], &file.text[clause.hi as usize..]);
    let blank = |s: &str| u32::try_from(s.len() - s.trim_start().len()).unwrap_or(0);
    let hi = clause.hi + blank(after);
    if let Some(rest) = after.trim_start().strip_prefix(',') {
        return Span::new(clause.file, clause.lo, hi + 1 + blank(rest));
    }
    let before = before.trim_end();
    if let Some(rest) = before.strip_suffix(',') {
        return Span::new(clause.file, len(rest), clause.hi);
    }
    match (before.strip_suffix("@guard("), after.trim_start().strip_prefix(')')) {
        (Some(rest), Some(tail)) => Span::new(clause.file, len(rest), hi + 1 + blank(tail)),
        _ => clause,
    }
}

fn len(s: &str) -> u32 {
    u32::try_from(s.len()).unwrap_or(u32::MAX)
}

fn statements(p: &Program) -> Vec<Break> {
    let of = |r: &RuleDecl| -> Vec<Break> {
        let Some(ExprKind::Block(body)) = r.body.expr().map(|e| &e.kind) else { return Vec::new() };
        let writes = |s: &&Stmt| matches!(s.kind, StmtKind::Assign { .. } | StmtKind::Mutate { .. });
        let gone = |s: &Stmt| Break {
            decl: p.qualified(&r.info),
            does: format!("the statement `{}` is gone", one_line(p.snippet(s.span))),
            span: s.span,
            text: "",
        };
        body.stmts.iter().filter(writes).map(gone).collect()
    };
    rules(p).flat_map(of).collect()
}

fn operators(p: &Program) -> Vec<Break> {
    let mut out = Vec::new();
    for r in rules(p) {
        let decl = p.qualified(&r.info);
        for e in r.clauses().map(|(_, g)| &g.cond).chain(r.body.expr()) {
            operators_in(p, &decl, e, &mut out);
        }
    }
    for f in p.fns.iter().filter(|f| p.module(f.info.module).library.is_none()) {
        if let Some(body) = f.body.expr() {
            operators_in(p, &p.qualified(&f.info), body, &mut out);
        }
    }
    out
}

fn operators_in(p: &Program, decl: &str, e: &Expr, out: &mut Vec<Break>) {
    walk_expr(p, e, &mut |x| {
        let swaps: Vec<(Span, Span, &str, &'static str)> = match &x.kind {
            ExprKind::Binary(BinOp::Add, l, r) => vec![(l.span, r.span, "+", "-")],
            ExprKind::Binary(BinOp::Sub, l, r) => vec![(l.span, r.span, "-", "+")],
            ExprKind::Binary(BinOp::And, l, r) => vec![(l.span, r.span, "and", "or")],
            ExprKind::Binary(BinOp::Or, l, r) => vec![(l.span, r.span, "or", "and")],
            ExprKind::Compare(first, rest) => {
                let lefts = std::iter::once(first.span).chain(rest.iter().map(|(_, r)| r.span));
                let link = |(l, (op, r)): (Span, &(CmpOp, Expr))| {
                    let (from, to) = match op {
                        CmpOp::Lt => ("<", "<="),
                        CmpOp::Le => ("<=", "<"),
                        CmpOp::Gt => (">", ">="),
                        CmpOp::Ge => (">=", ">"),
                        CmpOp::Eq => ("==", "!="),
                        CmpOp::Ne => ("!=", "=="),
                        CmpOp::In => return None,
                    };
                    Some((l, r.span, from, to))
                };
                lefts.zip(rest).filter_map(link).collect()
            }
            _ => Vec::new(),
        };
        out.extend(swaps.into_iter().filter_map(|(l, r, from, to)| swap(p, decl, l, r, from, to)));
    });
}

/// `from` between two operands becomes `to`. `None` when it is written with another symbol (`≤`).
fn swap(p: &Program, decl: &str, l: Span, r: Span, from: &str, to: &'static str) -> Option<Break> {
    let between = Span::new(l.file, l.hi, r.lo);
    let lo = l.hi + len(&p.snippet(between)[..p.snippet(between).find(from)?]);
    let was = one_line(p.snippet(l.to(r)));
    Some(Break {
        decl: decl.to_string(),
        does: format!("`{was}` has `{to}` for `{from}`"),
        span: Span::new(l.file, lo, lo + len(from)),
        text: to,
    })
}

fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}
