//! What is missing in a program: each `?name`, and each declaration without a body, with the type of what goes there and
//! the locals that it may read.

use spec_lang_ir::visit::{exprs_of, inside, walk_expr};
use spec_lang_ir::*;
use spec_lang_syntax::Span;
use spec_lang_types::{Checked, Type, TypeArg, erase};

/// A place for an expression.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hole {
    /// `price` of `?price`; of a declaration without a body, its name.
    pub name: String,
    pub decl: DeclRef,
    /// The `?name`, or all of the declaration.
    pub at: Span,
    pub stands: Stands,
    pub ty: Type,
    /// The parameters, then what is bound on the way to the hole, in the order of the text.
    pub locals: Vec<(Name, Type)>,
}

/// Where in its declaration a hole is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stands {
    /// `= ?h`: it is all of the body.
    Body,
    /// In a clause of a `@guard` or an `@access`, all of its condition.
    Guard,
    /// In something larger.
    Inside,
}

/// The holes that the program itself writes, in the order of its declarations.
pub fn holes(program: &Checked) -> Vec<Hole> {
    program.prog.own().flat_map(|d| of(program, d)).collect()
}

fn of(program: &Checked, d: DeclRef) -> Vec<Hole> {
    let p = &program.prog;
    let (params, body, clauses): (&[Param], Option<&Body>, Vec<&Guard>) = match d {
        DeclRef::Fn(f) => (&p.func(f).params, Some(&p.func(f).body), p.func(f).access.iter().collect()),
        DeclRef::Rule(r) => {
            (&p.rule(r).params, Some(&p.rule(r).body), p.rule(r).clauses().map(|(_, clause)| clause).collect())
        }
        _ => (&[], None, Vec::new()),
    };
    let params: Vec<(Name, Type)> = params.iter().map(|x| (x.name, erase(p, &x.ty, &[]))).collect();
    let mut found = Vec::new();
    for e in exprs_of(p, d) {
        walk_expr(p, e, &mut |x| {
            let ExprKind::Hole { name, .. } = &x.kind else { return };
            let is_all = |e: &Expr| e.span == x.span;
            let stands = if body.and_then(Body::expr).is_some_and(is_all) {
                Stands::Body
            } else if clauses.iter().any(|c| is_all(&c.cond)) {
                Stands::Guard
            } else {
                Stands::Inside
            };
            let mut locals = params.clone();
            // What a guard binds is there for the clauses behind it and for the body.
            for clause in clauses.iter().filter(|c| c.span.hi <= x.span.lo) {
                bound_where_it_holds(program, &clause.cond, &mut locals);
            }
            on_the_way(program, e, x.span, &mut locals);
            let ty = program.typed.ty(x).cloned().unwrap_or(Type::Error);
            found.push(Hole { name: name.clone(), decl: d, at: x.span, stands, ty, locals });
        });
    }
    found
}

fn holds(outer: Span, inner: Span) -> bool {
    outer.file == inner.file && outer.lo <= inner.lo && inner.hi <= outer.hi
}

/// The names that are bound between `e` and what stands `at` inside it.
fn on_the_way(program: &Checked, e: &Expr, at: Span, out: &mut Vec<(Name, Type)>) {
    let p = &program.prog;
    match &e.kind {
        ExprKind::Lambda(id) => {
            let lambda = p.lambda(*id);
            if let Some(Type::Func(takes, _)) = program.typed.ty(e) {
                out.extend(lambda.params.iter().copied().zip(takes.iter().cloned()));
            }
            if let LambdaBody::Block(b) = &lambda.body {
                in_block(program, b, at, out);
                return;
            }
        }
        ExprKind::Block(b) => {
            in_block(program, b, at, out);
            return;
        }
        ExprKind::If { cond, then, .. } if holds(then.span, at) => bound_where_it_holds(program, cond, out),
        ExprKind::Binary(BinOp::And | BinOp::Implies, l, r) if holds(r.span, at) => {
            bound_where_it_holds(program, l, out);
        }
        ExprKind::Match { scrutinee, arms } => {
            if let Some(arm) = arms.iter().find(|arm| holds(arm.value.span, at)) {
                let of = program.typed.ty(scrutinee).cloned().unwrap_or(Type::Error);
                in_pattern(p, &arm.pattern, &of, out);
            }
        }
        _ => {}
    }
    let mut next = None;
    inside(p, e, &mut |x| next = next.or(Some(x).filter(|x| holds(x.span, at))));
    if let Some(next) = next {
        on_the_way(program, next, at, out);
    }
}

fn in_block(program: &Checked, b: &Block, at: Span, out: &mut Vec<(Name, Type)>) {
    let p = &program.prog;
    let ty = |e: &Expr| program.typed.ty(e).cloned().unwrap_or(Type::Error);
    for s in &b.stmts {
        if !holds(s.span, at) {
            if s.span.hi > at.lo {
                return;
            }
            if let StmtKind::Let { name, ty: written, value, .. } = &s.kind {
                out.push((*name, written.as_ref().map_or_else(|| ty(value), |t| erase(p, t, &[]))));
            }
            continue;
        }
        match &s.kind {
            StmtKind::For { var, iter, body } if holds(body.span, at) => {
                out.push((*var, item(&ty(iter))));
                in_block(program, body, at, out);
            }
            StmtKind::While { body, .. } if holds(body.span, at) => in_block(program, body, at, out),
            StmtKind::If { cond, then, .. } if holds(then.span, at) => {
                bound_where_it_holds(program, cond, out);
                in_block(program, then, at, out);
            }
            StmtKind::If { els: Some(els), .. } if holds(els.span, at) => in_block(program, els, at, out),
            StmtKind::Match { scrutinee, arms } if arms.iter().any(|arm| holds(arm.body.span, at)) => {
                for arm in arms.iter().filter(|arm| holds(arm.body.span, at)).take(1) {
                    in_pattern(p, &arm.pattern, &ty(scrutinee), out);
                    in_block(program, &arm.body, at, out);
                }
            }
            _ => {
                let mut next = None;
                visit::walk_stmt(p, s, &mut |x| next = next.or(Some(x).filter(|x| holds(x.span, at))));
                if let Some(next) = next {
                    on_the_way(program, next, at, out);
                }
            }
        }
        return;
    }
}

/// The type of what a `for` goes through.
fn item(of: &Type) -> Type {
    match of {
        Type::List(t) | Type::Set(t) | Type::RangeOf(t) | Type::Array(t, _) => (**t).clone(),
        _ => Type::Error,
    }
}

/// The names that patterns in `cond` give a value where it holds.
fn bound_where_it_holds(program: &Checked, cond: &Expr, out: &mut Vec<(Name, Type)>) {
    match &cond.kind {
        ExprKind::Is { value, pattern, .. } => {
            in_pattern(&program.prog, pattern, program.typed.ty(value).unwrap_or(&Type::Error), out);
        }
        ExprKind::Binary(BinOp::And, l, r) => {
            bound_where_it_holds(program, l, out);
            bound_where_it_holds(program, r, out);
        }
        _ => {}
    }
}

fn in_pattern(p: &Program, pattern: &Pattern, of: &Type, out: &mut Vec<(Name, Type)>) {
    let mut fields = |fields: &[Field], own: &[TypeArg], args: &[PatArg]| {
        for (i, a) in args.iter().enumerate() {
            let at = a.name.as_ref().map_or(Some(i), |n| fields.iter().position(|f| f.name == *n));
            let ty = at.and_then(|i| fields.get(i)).map_or(Type::Error, |f| erase(p, &f.ty, own));
            in_pattern(p, &a.pattern, &ty, out);
        }
    };
    match (pattern, of) {
        (Pattern::Bind(name, _), _) => out.push((*name, of.clone())),
        (Pattern::Variant { args, .. }, Type::Option(t)) => {
            args.iter().for_each(|a| in_pattern(p, &a.pattern, t, out));
        }
        (Pattern::Variant { ty, tag, args, .. }, _) => {
            let own = if let Type::Named(_, own) = of { own.as_slice() } else { &[] };
            if let TypeDef::Sum(variants) = &p.ty(*ty).def
                && let Some(variant) = variants.get(*tag as usize)
            {
                fields(&variant.fields, own, args);
            }
        }
        (Pattern::Record { ty, args, .. }, _) => {
            let own = if let Type::Named(_, own) = of { own.as_slice() } else { &[] };
            if let TypeDef::Record(of) = &p.ty(*ty).def {
                fields(of, own, args);
            }
        }
        (Pattern::Tuple(parts, _), Type::Tuple(types)) => {
            parts.iter().zip(types).for_each(|(x, t)| in_pattern(p, x, t, out));
        }
        _ => {}
    }
}
