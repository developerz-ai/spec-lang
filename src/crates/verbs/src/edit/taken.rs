//! A new variant of a sum, and the arms that take it although nobody wrote them for it: `_`, or a name for whatever is
//! left. The program checks, so the reply to the edit is the one moment to ask whether these arms are right about it.

use super::request::{Change, Request};
use crate::Loaded;
use spec_lang_ir::visit::{exprs_of, walk_block, walk_expr, walk_stmts_in_block, walk_stmts_in_expr};
use spec_lang_ir::*;
use spec_lang_syntax::Span;
use spec_lang_wire::Object;
use std::borrow::Borrow;

/// An arm that decides about a variant it does not name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Taken {
    /// `tasks.Life.Paused`.
    pub variant: String,
    /// The declaration the arm is in.
    pub decl: String,
    /// `tasks.slg:23:3`.
    pub at: String,
    /// The arm as it is written.
    pub arm: String,
}

impl Taken {
    pub(super) fn json(&self) -> Object {
        Object::new().set("variant", &self.variant).set("decl", &self.decl).set("at", &self.at).set("arm", &self.arm)
    }
}

/// The arms of `after` that take a variant `before` does not have. One that `request` only renames is not new.
pub(super) fn taken(
    before: &Loaded<impl Borrow<Program>>,
    after: &Loaded<impl Borrow<Program>>,
    request: &Request,
) -> Vec<Taken> {
    let p = after.program.borrow();
    let mut out = Vec::new();
    for (sum, tag, variant) in new_variants(before, after, request) {
        for d in p.own() {
            for arms in matches(p, d) {
                out.extend(takers(p, &arms, sum, tag).into_iter().map(|at| Taken {
                    variant: variant.clone(),
                    decl: p.qualified(p.info(d)),
                    at: p.sources.location(at).to_string(),
                    arm: p.snippet(at).to_string(),
                }));
            }
        }
    }
    out
}

/// The variants of the sums that were there before, and that had others then: the sum, the variant, its name.
fn new_variants(
    before: &Loaded<impl Borrow<Program>>,
    after: &Loaded<impl Borrow<Program>>,
    request: &Request,
) -> Vec<(TypeId, u32, String)> {
    let (old, new) = (before.program.borrow(), after.program.borrow());
    let renamed = |name: &str| {
        request.edits.iter().any(|e| matches!(&e.change, Change::Rename { at: Some(_), to } if to == name))
    };
    let mut out = Vec::new();
    for d in &after.index().decls {
        let (DeclRef::Type(sum), Some(DeclRef::Type(was))) = (d.r, before.index().by_id(&d.id).map(|e| e.r)) else {
            continue;
        };
        let (TypeDef::Sum(now), TypeDef::Sum(had)) = (&new.ty(sum).def, &old.ty(was).def) else { continue };
        for (tag, v) in (0..).zip(now) {
            if !had.iter().any(|h| h.name == v.name) && !renamed(&v.name) {
                out.push((sum, tag, format!("{}.{}", d.name, v.name)));
            }
        }
    }
    out
}

/// The arms of one `match`: what each takes, and where it stands.
type Arms<'a> = Vec<(&'a Pattern, Span)>;

/// Every `match` of a declaration.
fn matches<'a>(p: &'a Program, d: DeclRef) -> Vec<Arms<'a>> {
    let (mut values, mut statements) = (Vec::new(), Vec::new());
    let mut value = |e: &'a Expr| {
        if let ExprKind::Match { arms, .. } = &e.kind {
            values.push(arms.iter().map(|a| (&a.pattern, a.span)).collect());
        }
    };
    let mut statement = |s: &'a Stmt| {
        if let StmtKind::Match { arms, .. } = &s.kind {
            statements.push(arms.iter().map(|a| (&a.pattern, a.span)).collect());
        }
    };
    for e in exprs_of(p, d) {
        walk_expr(p, e, &mut value);
        walk_stmts_in_expr(p, e, &mut statement);
    }
    if let DeclRef::Test(t) = d {
        walk_block(p, &p.test(t).body, &mut value);
        walk_stmts_in_block(p, &p.test(t).body, &mut statement);
    }
    values.append(&mut statements);
    values
}

/// The arms that take the variant `tag` of `sum` without naming it: where another arm asks which variant of `sum` it is,
/// they ask nothing.
fn takers(p: &Program, arms: &Arms<'_>, sum: TypeId, tag: u32) -> Vec<Span> {
    let all: Vec<Asks<'_>> = arms.iter().map(|(pattern, _)| Asks::of(p, pattern, sum)).collect();
    let asked = |way: &Way| all.iter().any(|a| a.which.iter().any(|(w, t)| w == way && *t == tag));
    let open: Vec<&Way> = all.iter().flat_map(|a| &a.which).map(|(w, _)| w).filter(|w| !asked(w)).collect();
    let takes = |a: &Asks<'_>| a.nothing.iter().any(|w| open.iter().any(|o| o.starts_with(w)));
    all.iter().zip(arms).filter(|(a, _)| takes(a)).map(|(_, (_, at))| *at).collect()
}

/// A part of a value: the variant or record it is in, if any, and which of the fields or items it is.
type Part = (Option<(TypeId, u32)>, usize);
type Way = Vec<Part>;

/// What a pattern asks of the variants of one sum.
struct Asks<'a> {
    p: &'a Program,
    sum: TypeId,
    /// Where it asks for a variant of the sum, and which.
    which: Vec<(Way, u32)>,
    /// Where it takes whatever is there.
    nothing: Vec<Way>,
}

impl<'a> Asks<'a> {
    fn of(p: &'a Program, pattern: &Pattern, sum: TypeId) -> Self {
        let mut out = Asks { p, sum, which: Vec::new(), nothing: Vec::new() };
        out.add(pattern, &mut Way::new());
        out
    }

    fn add(&mut self, pattern: &Pattern, way: &mut Way) {
        match pattern {
            Pattern::Wild | Pattern::Bind(..) => self.nothing.push(way.clone()),
            Pattern::Variant { ty, tag, args, .. } => {
                if *ty == self.sum {
                    self.which.push((way.clone(), *tag));
                }
                let TypeDef::Sum(variants) = &self.p.ty(*ty).def else { return };
                let fields = variants.get(*tag as usize).map_or(&[][..], |v| &v.fields);
                self.fields(args, fields, (*ty, *tag), way);
            }
            Pattern::Record { ty, args, .. } => {
                let TypeDef::Record(fields) = &self.p.ty(*ty).def else { return };
                self.fields(args, fields, (*ty, 0), way);
            }
            Pattern::Tuple(items, _) => {
                for (i, x) in items.iter().enumerate() {
                    self.inside(x, (None, i), way);
                }
            }
            Pattern::Value(_) | Pattern::Range { .. } | Pattern::Call { .. } | Pattern::Failure { .. } => {}
        }
    }

    fn fields(&mut self, args: &[PatArg], fields: &[Field], of: (TypeId, u32), way: &mut Way) {
        for (i, a) in args.iter().enumerate() {
            let named = a.name.as_ref().and_then(|n| fields.iter().position(|f| f.name == *n));
            self.inside(&a.pattern, (Some(of), named.unwrap_or(i)), way);
        }
    }

    fn inside(&mut self, pattern: &Pattern, part: Part, way: &mut Way) {
        way.push(part);
        self.add(pattern, way);
        way.pop();
    }
}
