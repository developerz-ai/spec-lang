//! The numbers and texts a body may name: those that the program writes, each with how much it weighs. One that only an
//! example has weighs most, for a body made of it says the example again.

use crate::hole::Hole;
use crate::ops::SPECIAL;
use spec_lang_ir::visit::{exprs_of, types_of, walk_block, walk_expr};
use spec_lang_ir::*;
use spec_lang_types::{Checked, Type};
use std::collections::BTreeMap;

/// So many of one type, the lightest first.
const MOST: usize = 12;

/// The longest text that is taken over.
const LONGEST: usize = 40;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Literal {
    pub(crate) text: String,
    pub(crate) ty: Type,
    pub(crate) weight: u16,
}

/// The literals for `hole`, by their type, those that weigh least first.
pub(crate) fn literals(program: &Checked, hole: &Hole) -> Vec<Literal> {
    let mut all = Found { program, found: BTreeMap::new() };
    let int = Type::int();
    for (text, ty, weight) in
        [("0", int.clone(), 1), ("1", int.clone(), 1), ("2", int, 2), ("\"\"", Type::Text, 1), ("0s", Type::Time, 1)]
    {
        all.add(text, ty, weight);
    }
    let p = &program.prog;
    let own = hole.decl;
    let file = p.info(own).span.file;
    // What the types of the declaration claim, then what it says itself, but for its examples.
    for t in types_of(p, own) {
        all.of_type(t, 1, 0);
    }
    let of_examples: Vec<&Expr> =
        if let DeclRef::Fn(f) = own { p.func(f).cases.iter().flat_map(of_case).collect() } else { Vec::new() };
    let is_example = |e: &Expr| of_examples.iter().any(|x| std::ptr::eq(*x, e));
    exprs_of(p, own).into_iter().filter(|e| !is_example(e)).for_each(|e| all.of_expr(e, 1));
    of_examples.iter().for_each(|e| all.of_expr(e, SPECIAL));
    for d in p.own().filter(|d| *d != own && p.info(*d).span.file == file) {
        let weight = match d {
            DeclRef::Test(t) => {
                walk_block(p, &p.test(t).body, &mut |e| all.one(e, SPECIAL));
                SPECIAL
            }
            DeclRef::Type(_) | DeclRef::Fn(_) | DeclRef::Rule(_) | DeclRef::Law(_) | DeclRef::State(_) => 2,
            _ => continue,
        };
        let cases: Vec<&Expr> =
            if let DeclRef::Fn(f) = d { p.func(f).cases.iter().flat_map(of_case).collect() } else { Vec::new() };
        for e in exprs_of(p, d) {
            let of_a_case = cases.iter().any(|x| std::ptr::eq(*x, e));
            all.of_expr(e, if of_a_case { SPECIAL } else { weight });
        }
    }
    all.sorted()
}

fn of_case(c: &Case) -> Vec<&Expr> {
    let expected = match &c.expect {
        Expect::Value(e) => vec![e],
        Expect::Fail(f) => f.args.iter().flatten().collect(),
    };
    c.args.iter().flatten().chain(expected).collect()
}

struct Found<'a> {
    program: &'a Checked,
    /// By the type and the text, the least anybody says it weighs, and when it was found.
    found: BTreeMap<(Type, String), (u16, usize)>,
}

impl Found<'_> {
    fn add(&mut self, text: &str, ty: Type, weight: u16) {
        let next = self.found.len();
        let known = self.found.entry((ty, text.to_string())).or_insert((weight, next));
        known.0 = known.0.min(weight);
    }

    fn of_expr(&mut self, e: &Expr, weight: u16) {
        let p = &self.program.prog;
        walk_expr(p, e, &mut |x| self.one(x, weight));
    }

    /// `e` itself, if it is a literal.
    fn one(&mut self, e: &Expr, weight: u16) {
        let is_number = |e: &Expr| matches!(e.kind, ExprKind::Int(_) | ExprKind::Num(_));
        let is_literal = match &e.kind {
            ExprKind::Text(_) | ExprKind::Lit(Lit::Date(_) | Lit::Url(_)) => true,
            ExprKind::Unary(UnOp::Neg, x) | ExprKind::Quant(x, _) => is_number(x),
            _ => is_number(e),
        };
        let text = self.program.prog.snippet(e.span);
        if let Some(ty) = self.program.typed.ty(e).filter(|_| is_literal && text.len() <= LONGEST && !text.is_empty()) {
            // A text that is written over two lines, or a number a kind has put here, has another form.
            if !text.contains('\n')
                && (text.starts_with(|c: char| c.is_ascii_digit() || "-\"".contains(c)) || text.contains("\""))
            {
                self.add(text, ty.clone(), weight);
            }
        }
    }

    /// What the claims of `t` name, and those of the types it is made of, `deep` names away from where it is written.
    fn of_type(&mut self, t: &Ty, weight: u16, deep: usize) {
        let p = &self.program.prog;
        match t {
            Ty::Range(r) if r.base == Ty::Int => {
                for n in [r.lo, r.hi] {
                    self.add(&n.text(None), Type::int(), weight);
                }
            }
            Ty::Where(_, claim) => {
                let claim: &Expr = &p.claim(claim.id).expr;
                self.of_expr(claim, weight);
            }
            Ty::Len(_, lo, hi) => {
                for n in [lo, hi] {
                    if let Size::Is(n) = n {
                        self.add(&n.to_string(), Type::int(), weight + 1);
                    }
                }
            }
            Ty::Named(id, args) if deep < 2 => match &p.ty(*id).def {
                TypeDef::Alias(of) => self.of_type(&of.subst(args), weight, deep + 1),
                TypeDef::Record(fields) => fields.iter().for_each(|f| self.of_type(&f.ty, weight + 1, deep + 1)),
                TypeDef::Sum(variants) => {
                    variants.iter().flat_map(|v| &v.fields).for_each(|f| self.of_type(&f.ty, weight + 1, deep + 1));
                }
                TypeDef::Rules(_) => {}
            },
            _ => {}
        }
        t.inside().into_iter().for_each(|x| self.of_type(x, weight, deep));
    }

    fn sorted(self) -> Vec<Literal> {
        let mut all: Vec<((Type, String), (u16, usize))> = self.found.into_iter().collect();
        all.sort_by_key(|(_, at)| *at);
        let mut of: BTreeMap<Type, usize> = BTreeMap::new();
        let mut out = Vec::new();
        for ((ty, text), (weight, _)) in all {
            let there = of.entry(ty.clone()).or_default();
            if *there < MOST {
                *there += 1;
                out.push(Literal { text, ty, weight });
            }
        }
        out
    }
}
