//! What a line leaves out because it can be worked out, shown between its words: the type of a `let`, the parameter an
//! argument is for, what a rule touches that writes no `@uses`.

use crate::nodes::{self, Node};
use crate::view::View;
use spec_lang_check::effects::{Effects, infer};
use spec_lang_ir::{Callee, DeclRef, Expr, ExprKind, Field, NameTarget, Param, Program, Stmt, StmtKind, TypeDef};
use spec_lang_syntax::Span;
use spec_lang_syntax::ast::{self, Body, Tail, Value};
use spec_lang_syntax::lexer::lex_from;
use spec_lang_syntax::token::{Punct, TokenKind};
use spec_lang_types::Type;
use spec_lang_verbs::names::{expressions_in, statements_in, written_in};
use spec_lang_wire::{Json, Object};
use std::collections::BTreeMap;

/// Kinds of `InlayHintKind`.
const TYPE: u32 = 1;
const PARAMETER: u32 = 2;

/// A longer label is cut: the whole stands in its hover.
const LONGEST: usize = 32;

struct Hint {
    at: u32,
    label: String,
    kind: Option<u32>,
    /// What stands before and after it is no part of the label, so it needs a gap.
    gap: bool,
    /// What an editor writes when somebody takes the hint into the text: where, and what.
    write: Option<(u32, String)>,
}

/// `textDocument/inlayHint` for the bytes `lo..hi` of the document.
pub(crate) fn hints(v: &View<'_>, lo: u32, hi: u32) -> Json {
    let mut all = types(v);
    all.extend(parameters(v));
    all.extend(effects(v));
    all.sort_by_key(|h| h.at);
    let place = |at: u32| v.now(Span::new(v.file, at, at)).map(|(now, _)| now);
    let one = |h: Hint| {
        let at = place(h.at).filter(|at| (lo..=hi).contains(at))?;
        let short: String = h.label.chars().take(LONGEST).collect();
        let is_cut = short.len() < h.label.len();
        let label = if is_cut { format!("{short}..") } else { h.label.clone() };
        let edit = h.write.and_then(|(at, text)| {
            let at = v.lines.position(place(at)?);
            let range = Object::new().set("start", at.clone()).set("end", at);
            Some([Object::new().set("range", range).set("newText", text)].into_iter().collect::<Json>())
        });
        Some(
            Object::new()
                .set("position", v.lines.position(at))
                .set("label", label)
                .set_opt("kind", h.kind)
                .set_opt("textEdits", edit)
                .set_opt("tooltip", is_cut.then_some(h.label))
                .set_opt("paddingLeft", h.gap.then_some(true))
                .set_opt("paddingRight", (h.kind == Some(PARAMETER)).then_some(true)),
        )
    };
    all.into_iter().filter_map(one).collect()
}

/// The type behind the name of each `let`, `var` and `for` that writes none, but where the value says it already.
fn types(v: &View<'_>) -> Vec<Hint> {
    let p = v.p;
    // The type of a name of a loop is that of a word that reads it.
    let mut read: BTreeMap<u32, &Type> = BTreeMap::new();
    for e in expressions_in(p, v.file).filter(|e| matches!(e.kind, ExprKind::Local(_))) {
        if let (Some(name), Some(ty)) = (p.name_at(v.file, e.span.lo), v.typed.ty(e))
            && let NameTarget::Local(bound) = name.to
        {
            read.insert(bound.lo, ty);
        }
    }
    let one = |s: &Stmt| {
        let bound = p.names_in(s.span).find(|n| n.to == NameTarget::Local(n.span))?.span;
        let ty = match &s.kind {
            StmtKind::Let { ty: None, value, .. } if !says_its_type(value) => v.typed.ty(value)?,
            StmtKind::For { .. } => *read.get(&bound.lo)?,
            _ => return None,
        };
        let label = format!(": {}", ty.text(p));
        let is_let = matches!(s.kind, StmtKind::Let { .. });
        let write = ty.text_in(p, v.home).filter(|_| is_let).map(|text| (bound.hi, format!(": {text}")));
        Some(Hint { at: bound.hi, label, kind: Some(TYPE), gap: false, write })
    };
    statements_in(p, v.file).filter_map(one).collect()
}

/// Whether a reader sees the type of a value in it: a literal, or a call of the type.
fn says_its_type(value: &Expr) -> bool {
    match &value.kind {
        ExprKind::Bool(_) | ExprKind::Int(_) | ExprKind::Num(_) | ExprKind::Text(_) | ExprKind::Lit(_) => true,
        ExprKind::Interp(_) | ExprKind::Unit => true,
        ExprKind::Call { callee, .. } => matches!(callee, Callee::Record(_) | Callee::Word(_) | Callee::Token),
        ExprKind::With { recv, .. } => says_its_type(recv),
        _ => false,
    }
}

/// The parameter each argument without a name is for, but where the argument is called like it, and where a call takes
/// one thing that has a name of its own.
fn parameters(v: &View<'_>) -> Vec<Hint> {
    let mut out = Vec::new();
    nodes::walk(v.tree, &mut |node| {
        let Node::Expr(ast::Expr { kind: ast::ExprKind::Call(of, args), .. }) = node else { return };
        let called = match &of.kind {
            ast::ExprKind::Name(_) => of.span,
            ast::ExprKind::Field(_, name) => name.span,
            _ => return,
        };
        let Some(names) = v.p.name_at(v.file, called.lo).and_then(|n| taken_by(v.p, n.to)) else { return };
        for (arg, name) in args.iter().zip(&names).take_while(|(arg, _)| arg.name.is_none()) {
            let text = v.p.snippet(arg.value.span);
            let last = text.rsplit(|c: char| !(c.is_alphanumeric() || c == '_')).next().unwrap_or("");
            let is_bare =
                matches!(arg.value.kind, ast::ExprKind::Num(_) | ast::ExprKind::Bool(_) | ast::ExprKind::Text(_))
                    || text == "none";
            if last != name && (names.len() > 1 || is_bare) {
                let label = format!("{name}:");
                out.push(Hint { at: arg.span.lo, label, kind: Some(PARAMETER), gap: false, write: None });
            }
        }
    });
    out
}

/// The names of what a call of this takes, in their order.
fn taken_by(p: &Program, to: NameTarget) -> Option<Vec<String>> {
    let fields = |all: &[Field]| all.iter().map(|f| f.name.to_string()).collect();
    let params = |all: &[Param]| all.iter().map(|x| x.name.to_string()).collect();
    Some(match to {
        NameTarget::Decl(DeclRef::Fn(f)) => params(&p.func(f).params),
        NameTarget::Decl(DeclRef::Rule(r)) => params(&p.rule(r).params),
        NameTarget::Decl(DeclRef::Test(t)) => params(&p.test(t).params),
        NameTarget::Decl(DeclRef::Type(t)) => match &p.ty(t).def {
            TypeDef::Record(all) => fields(all),
            _ => return None,
        },
        NameTarget::Variant(t, tag) => match &p.ty(t).def {
            TypeDef::Sum(variants) => fields(&variants.get(tag as usize)?.fields),
            _ => return None,
        },
        NameTarget::Op(e) => params(p.effect_op(e)?.params.as_deref()?),
        _ => return None,
    })
}

/// Behind the head of each `fn`, rule and task without `@uses`, the one it would have.
fn effects(v: &View<'_>) -> Vec<Hint> {
    let p = v.p;
    let open: Vec<DeclRef> = written_in(p, v.file)
        .filter(|d| matches!(d, DeclRef::Fn(_) | DeclRef::Rule(_)) && p.info(*d).uses_span.is_none())
        .collect();
    if open.is_empty() {
        return Vec::new();
    }
    let (fns, rules) = infer(p);
    let one = |d: DeclRef| {
        let of: &Effects = match d {
            DeclRef::Fn(f) => fns.get(f.index())?,
            DeclRef::Rule(r) => rules.get(r.index())?,
            _ => return None,
        };
        let labels: Vec<String> = of.labels(p, p.info(d).module).into_iter().collect();
        let tree = p.ast_of(d).filter(|_| !labels.is_empty())?;
        let label = format!("@uses({})", labels.join(", "));
        let write = Some((head(p, tree), format!("{label}\n")));
        Some(Hint { at: end_of_head(p, tree)?, label, kind: None, gap: true, write })
    };
    open.into_iter().filter_map(one).collect()
}

/// Where a declaration begins behind its notes.
pub(crate) fn head(p: &Program, d: &ast::Decl) -> u32 {
    let after = d.notes.last().map_or(d.span.lo, |n| n.span.hi);
    let text = p.snippet(Span { lo: after, ..d.kind.span });
    let blank = text.len() - text.trim_start().len();
    after + u32::try_from(blank).unwrap_or(0)
}

/// Behind the last word before the `=` of a body.
fn end_of_head(p: &Program, d: &ast::Decl) -> Option<u32> {
    let body = match &d.tail {
        Tail::Body(Body::Value(Value::Expr(e))) => e.span,
        Tail::Body(Body::Value(Value::Block(b))) => b.span,
        Tail::Body(Body::Value(Value::Match(m))) => m.span,
        Tail::Body(Body::Machine(b)) => b.span,
        Tail::Body(Body::Foreign { lang, .. }) => lang.span,
        _ => return None,
    };
    let text = p.sources.get(body.file)?.text.get(..body.lo as usize)?;
    let tokens = lex_from(body.file, text, d.name.span.lo as usize);
    let equals = tokens.iter().rposition(|t| t.kind == TokenKind::Punct(Punct::Eq))?;
    Some(tokens.get(equals.checked_sub(1)?)?.span.hi)
}
