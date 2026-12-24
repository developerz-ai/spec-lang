//! A plan as the expression that the program would run, and as the text that somebody would write.

use crate::bank::{Bank, TermNo};
use crate::form::{Form, Level, Written};
use crate::hole::Hole;
use crate::ops::Ops;
use crate::search::Body;
use crate::split::{Plan, Weighed};
use crate::weave::Piece;
use spec_lang_ir::*;
use spec_lang_syntax::Span;
use spec_lang_types::Type;
use std::collections::BTreeMap;
use std::sync::Arc;

/// A body, and what stands at the hole of each function that it asks of the items of something.
#[derive(Clone, Debug)]
pub(crate) struct Whole {
    pub(crate) expr: Arc<Expr>,
    pub(crate) asks: Vec<(Span, Arc<Expr>)>,
}

/// Writes plans of the terms of one bank.
pub(crate) struct Writer<'x, 's, 'a, 'p> {
    pub(crate) p: &'p Program,
    pub(crate) hole: &'x Hole,
    pub(crate) ops: &'x Ops,
    pub(crate) bank: &'x Bank<'s, 'a, 'p>,
}

type Asks = Vec<(Span, TermNo, TermNo)>;

impl Writer<'_, '_, '_, '_> {
    // ---- a plan as an expression ----

    /// The body, and what stands at the hole of each function that it asks. `None` when one of them would have to be
    /// two at once.
    pub(crate) fn whole(&self, plan: &Plan) -> Option<Whole> {
        let mut asks = Vec::new();
        let e = self.expr(plan, &mut asks)?;
        let asked = |(at, receiver, body)| Some((at, Arc::new(self.bank.asked(receiver, body)?)));
        Some(Whole { expr: Arc::new(e), asks: asks.into_iter().map(asked).collect::<Option<_>>()? })
    }

    pub(crate) fn expr(&self, plan: &Plan, asks: &mut Asks) -> Option<Expr> {
        let term = |t: TermNo, asks: &mut Asks| self.bank.asks(t, asks).then(|| self.bank.expr(t));
        let new = |kind| Expr::new(kind, self.hole.at);
        Some(match plan {
            Plan::Term(t) => term(*t, asks)?,
            Plan::Make(op, of) => {
                let of = of.iter().map(|plan| self.expr(plan, asks)).collect::<Option<_>>()?;
                self.bank.made_of(*op, of)?
            }
            Plan::Weave(pieces) => {
                let part = |piece: &Piece| {
                    Some(match piece {
                        Piece::Text(text) => InterpPart::Lit(text.clone()),
                        Piece::Term(t) => InterpPart::Expr(term(*t, asks)?),
                    })
                };
                new(ExprKind::Interp(pieces.iter().map(part).collect::<Option<_>>()?))
            }
            Plan::If(c, a, b) => {
                let cond = Box::new(term(*c, asks)?);
                let (then, els) = (Box::new(self.expr(a, asks)?), Box::new(self.expr(b, asks)?));
                new(ExprKind::If { cond, then, els })
            }
            Plan::And(c, a) | Plan::Or(c, a) => {
                let op = if matches!(plan, Plan::And(..)) { BinOp::And } else { BinOp::Or };
                let (l, r) = (Box::new(term(*c, asks)?), Box::new(self.expr(a, asks)?));
                new(ExprKind::Binary(op, l, r))
            }
            Plan::Match(s, arms) => {
                let scrutinee = Box::new(term(*s, asks)?);
                let ty = self.ops.types.get(self.bank.term(*s).ty as usize)?;
                let id = match ty {
                    Type::Named(id, _) => *id,
                    Type::Option(_) => self.p.option_type,
                    _ => return None,
                };
                let of = |tag: u32| match &self.p.ty(id).def {
                    TypeDef::Sum(variants) => variants.get(tag as usize).map_or(0, |v| v.fields.len()),
                    _ => 0,
                };
                let mut all = Vec::new();
                for (i, (tag, arm)) in arms.iter().enumerate() {
                    let wild = (0..of(*tag)).map(|_| PatArg { name: None, pattern: Pattern::Wild }).collect();
                    let pattern = if i + 1 == arms.len() {
                        Pattern::Wild
                    } else {
                        Pattern::Variant { ty: id, tag: *tag, args: wild, span: self.hole.at }
                    };
                    let value = self.expr(arm, asks)?;
                    all.push(Arm { pattern, value, of: i, span: self.hole.at });
                }
                new(ExprKind::Match { scrutinee, arms: all })
            }
        })
    }

    // ---- a plan as text ----

    pub(crate) fn written(&self, w: &Weighed) -> Body {
        let mut special = false;
        terms_of(&w.plan, &mut |t| self.bank.walk(t, &mut |t| special |= self.bank.term(t).special));
        Body { text: self.text(&w.plan, &|_| None).text, weight: w.weight, special }
    }

    pub(crate) fn text(&self, plan: &Plan, called: &dyn Fn(TermNo) -> Option<String>) -> Written {
        let term = |t: TermNo| self.bank.text(t, called);
        match plan {
            Plan::Term(t) => term(*t),
            Plan::Make(op, _) if self.bank.is_chain(*op) => {
                let mut parts = Vec::new();
                self.chain(*op, plan, &mut parts);
                // In the order of their names, and a number last.
                parts.sort_by_key(|part| match part {
                    Plan::Term(t) => (!self.bank.term(*t).reads, *t),
                    _ => (false, TermNo::MAX),
                });
                let texts = parts.iter().map(|part| self.text(part, called));
                let joined = texts.reduce(|all, next| self.bank.written(*op, &[all, next], &|_| false));
                joined.unwrap_or_else(|| Written::word("()"))
            }
            Plan::Make(op, of) => {
                let is_fixed = |n: usize| matches!(of.get(n), Some(Plan::Term(t)) if !self.bank.term(*t).reads);
                let of: Vec<Written> = of.iter().map(|plan| self.text(plan, called)).collect();
                self.bank.written(*op, &of, &is_fixed)
            }
            Plan::Weave(pieces) => {
                let part = |piece: &Piece| match piece {
                    // Without the marks around it.
                    Piece::Text(text) => {
                        let quoted = quote(text);
                        quoted.get(1..quoted.len() - 1).unwrap_or_default().to_string()
                    }
                    Piece::Term(t) => format!("{{{}}}", term(*t).text),
                };
                Written::word(&format!("\"{}\"", pieces.iter().map(part).collect::<String>()))
            }
            Plan::If(c, a, b) => {
                let form =
                    Form::of("if {0} then {1} else {2}", &[Level::Implies, Level::Implies, Level::Implies], Level::Any);
                // An `if` may stand behind `else`, and there alone.
                let mut els = self.text(b, called);
                if matches!(**b, Plan::If(..)) {
                    els.level = Level::Implies;
                }
                form.with(&[term(*c), self.text(a, called), els])
            }
            Plan::And(c, a) => Form::infix("and", Level::And, Level::Not).with(&[term(*c), self.text(a, called)]),
            Plan::Or(c, a) => Form::infix("or", Level::Or, Level::And).with(&[term(*c), self.text(a, called)]),
            Plan::Match(s, arms) => self.text_of_match(*s, arms, called),
        }
    }

    /// The parts of `a + b + c`, however it was put together.
    fn chain(&self, op: u32, plan: &Plan, out: &mut Vec<Plan>) {
        match plan {
            Plan::Make(of_op, of) if *of_op == op => of.iter().for_each(|part| self.chain(op, part, out)),
            Plan::Term(t) => match self.bank.parts_of(*t, op) {
                Some(parts) => parts.into_iter().for_each(|t| self.chain(op, &Plan::Term(t), out)),
                None => out.push(plan.clone()),
            },
            _ => out.push(plan.clone()),
        }
    }

    fn text_of_match(&self, s: TermNo, arms: &[(u32, Plan)], called: &dyn Fn(TermNo) -> Option<String>) -> Written {
        let none = || Written { text: "()".into(), level: Level::Atom };
        let Some(ty) = self.ops.types.get(self.bank.term(s).ty as usize) else { return none() };
        let (id, outer) = match ty {
            Type::Named(id, _) => (*id, self.p.name_in(self.p.info(self.hole.decl).module, DeclRef::Type(*id))),
            _ => (self.p.option_type, None),
        };
        let outer = outer.and_then(|name| Some(format!("{}.", name.rsplit_once('.')?.0))).unwrap_or_default();
        let TypeDef::Sum(variants) = &self.p.ty(id).def else { return none() };
        let mut out: Vec<(Vec<String>, String)> = Vec::new();
        for (tag, arm) in arms {
            let Some(variant) = variants.get(*tag as usize) else { return none() };
            // What the arm reads of the value has a name in the pattern.
            let mut binds: BTreeMap<String, String> = BTreeMap::new();
            terms_of(arm, &mut |t| {
                self.bank.walk(t, &mut |x| {
                    if let Some(field) = self.bank.field_of(x, s) {
                        binds.insert(field.to_string(), self.free(field.as_str()));
                    }
                });
            });
            let own =
                |t: TermNo| self.bank.field_of(t, s).and_then(|f| binds.get(f.as_str()).cloned()).or_else(|| called(t));
            let fields: Vec<String> =
                variant.fields.iter().map(|f| binds.get(f.name.as_str()).cloned().unwrap_or("_".into())).collect();
            let pattern = match fields.as_slice() {
                [] => format!("{outer}{}", variant.name),
                fields => format!("{outer}{}({})", variant.name, fields.join(", ")),
            };
            let value = self.text(arm, &own).text;
            match out.iter_mut().find(|(_, other)| binds.is_empty() && *other == value) {
                Some((patterns, _)) => patterns.push(pattern),
                None => out.push((vec![pattern], value)),
            }
        }
        // A variant that no example has goes with the last arm.
        if arms.len() < variants.len()
            && let Some((patterns, _)) = out.last_mut()
        {
            *patterns = vec!["_".into()];
        }
        let arms: String =
            out.iter().map(|(patterns, value)| format!(" {} => {value};", patterns.join(" | "))).collect();
        Written { text: format!("match {} {{{arms} }}", self.bank.text(s, called).text), level: Level::Atom }
    }

    /// `name`, or one like it that nothing is called here: a name in scope would be compared and not bound.
    fn free(&self, name: &str) -> String {
        let module = self.p.module(self.p.info(self.hole.decl).module);
        let is_taken = |name: &str| {
            self.hole.locals.iter().any(|(n, _)| *n == name)
                || module.decls.iter().any(|d| self.p.info(*d).name == name)
        };
        let mut free = name.to_string();
        while is_taken(&free) {
            free.insert_str(0, "its_");
        }
        free
    }
}

/// Calls `f` on every term that a plan is made of.
pub(crate) fn terms_of(plan: &Plan, f: &mut dyn FnMut(TermNo)) {
    match plan {
        Plan::Term(t) => f(*t),
        Plan::Weave(pieces) => pieces.iter().for_each(|piece| {
            if let Piece::Term(t) = piece {
                f(*t);
            }
        }),
        Plan::Make(_, of) => of.iter().for_each(|plan| terms_of(plan, f)),
        Plan::If(c, a, b) => {
            f(*c);
            terms_of(a, f);
            terms_of(b, f);
        }
        Plan::And(c, a) | Plan::Or(c, a) => {
            f(*c);
            terms_of(a, f);
        }
        Plan::Match(s, arms) => {
            f(*s);
            arms.iter().for_each(|(_, arm)| terms_of(arm, f));
        }
    }
}
