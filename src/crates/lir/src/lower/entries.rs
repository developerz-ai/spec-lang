//! A write whose entry the text does not tell, as an ordinary claim: `let $named: 1..=1 = if $key == $entry then 1 else 0;`
//! before it. The entries a note names are read before the body
//! ([decision 011](../../../../../docs/decisions/011-writes-name-their-entries.md)).

use super::{Code, R};
use crate::node::*;
use crate::prim::Prim;
use crate::ty::{DTy, LTy};
use spec_lang_ir as ir;
use spec_lang_ir::entries::{Ask, Named, is_new};
use spec_lang_ir::{RuleId, StateId};
use spec_lang_syntax::Span;

/// What the rule being lowered has to ask, and the locals that hold the keys its note names.
#[derive(Debug, Default)]
pub(crate) struct Names<'p> {
    asks: &'p [Ask],
    entries: Vec<(StateId, Vec<Part>)>,
}

/// One step of a path, its key in a local or worked out where it stands.
#[derive(Clone, Debug)]
enum Part {
    Field(ir::Name),
    /// With whether it is an Option: `none` where the key failed.
    Key(Expr, bool),
}

impl<'p> Code<'_, 'p> {
    /// The body of `r`, its named keys read before it.
    pub(crate) fn naming(&mut self, r: &'p ir::RuleDecl, body: impl FnOnce(&mut Self) -> R<Expr>) -> R<Expr> {
        if r.asks.is_empty() {
            return body(self);
        }
        let mark = self.mark();
        let mut stmts = Vec::new();
        let asked = |n: &&Named| n.state().is_some_and(|s| r.asks.iter().any(|a| a.state == s));
        let entries = self.entries_of(r.entries.iter().filter(asked), &mut stmts)?;
        self.names = Names { asks: &r.asks, entries };
        let body = body(self);
        self.names = Names::default();
        self.reset(mark);
        let body = body?;
        let (ty, span) = (body.ty.clone(), body.span);
        stmts.extend(match body.kind {
            ExprKind::Block(b) => b.stmts,
            _ => vec![Stmt::new(StmtKind::Return(Some(body)), span)],
        });
        Ok(Expr::new(ExprKind::Block(Block { stmts, ty: ty.clone(), span }), ty, span))
    }

    /// The paths that `named` name, each key in a local that `stmts` binds.
    fn entries_of(
        &mut self,
        named: impl Iterator<Item = &'p Named>,
        stmts: &mut Vec<Stmt>,
    ) -> R<Vec<(StateId, Vec<Part>)>> {
        let mut out = Vec::new();
        for n in named.filter(|n| !is_new(self.low.prog, n)) {
            let Some(state) = n.state() else { continue };
            let mut path = Vec::new();
            for step in &n.place.path {
                path.push(match step {
                    ir::PlaceStep::Field(f) => Part::Field(*f),
                    ir::PlaceStep::Index(key) => {
                        let key = self.expr(key)?;
                        let may_fail = !is_total(&key);
                        let key = if may_fail { or_none(key) } else { key };
                        Part::Key(self.hold("entry", key, stmts), may_fail)
                    }
                });
            }
            out.push((state, path));
        }
        Ok(out)
    }

    /// `value` in a new local, bound at the end of `stmts`.
    pub(super) fn hold(&mut self, name: &str, value: Expr, stmts: &mut Vec<Stmt>) -> Expr {
        let (name, ty, span) = (self.name(name), value.ty.clone(), value.span);
        self.bind(&name, ty.clone());
        let kind = StmtKind::Let { name: name.clone(), mutable: false, ty: ty.clone(), check: None, value };
        stmts.push(Stmt::new(kind, span));
        Expr::new(ExprKind::Local(name), ty, span)
    }

    fn asked(&self, at: Span, through: Option<RuleId>) -> Vec<Ask> {
        self.names.asks.iter().filter(|a| a.at == at && a.through == through).copied().collect()
    }

    /// Puts before the write `kind`, at the place `at` of the program, the question whether its entry is a named one.
    /// `is_keyed`: the first argument of a change is a key too.
    pub(crate) fn ask_write(
        &mut self,
        at: &ir::Place,
        is_keyed: bool,
        mut kind: StmtKind,
        stmts: &mut Vec<Stmt>,
    ) -> StmtKind {
        let Some(ask) = self.asked(at.span, None).pop() else { return kind };
        let (place, values): (&mut Place, Vec<&mut Expr>) = match &mut kind {
            StmtKind::Assign { place, value } => (place, vec![value]),
            StmtKind::Mutate { place, args, .. } => (place, args.iter_mut().collect()),
            _ => return kind,
        };
        // The order stays: the value or the arguments, then the keys, then the write.
        let mut last = None;
        for value in values {
            if value.ty == LTy::Never {
                return kind;
            }
            let is_literal = matches!(value.kind, ExprKind::Text(_));
            let held = if is_literal { value.clone() } else { self.hold("value", value.clone(), stmts) };
            last = last.or_else(|| Some(held.clone()));
            *value = held;
        }
        let mut path = Vec::new();
        for (step, of) in place.path.iter_mut().zip(&at.path) {
            path.push(match (step, of) {
                (PlaceStep::MapKey(key) | PlaceStep::ListIndex(key) | PlaceStep::ArrayIndex(key), _) => {
                    let held = self.hold("key", key.clone(), stmts);
                    *key = held.clone();
                    Part::Key(held, false)
                }
                (PlaceStep::Field { .. }, ir::PlaceStep::Field(name)) => Part::Field(*name),
                (PlaceStep::Field { .. }, ir::PlaceStep::Index(_)) => return kind,
            });
        }
        path.extend(last.filter(|_| is_keyed).map(|key| Part::Key(key, false)));
        self.must_be_named(ask.state, &path, at.span, stmts);
        kind
    }

    /// `call` of `r` at `span`, after the question whether the entries that the note of `r` names are named here.
    pub(crate) fn ask_call(&mut self, r: RuleId, call: ExprKind, ty: LTy, span: Span) -> R<ExprKind> {
        let asks = self.asked(span, Some(r));
        let (false, ExprKind::CallRule { rule, args }) = (asks.is_empty(), call.clone()) else { return Ok(call) };
        let d = self.low.prog.rule(r);
        let (mark, mut stmts, mut held) = (self.mark(), Vec::new(), Vec::new());
        let callers = std::mem::take(&mut self.stands_for);
        for (param, arg) in d.params.iter().zip(args) {
            let value = match (arg, &param.default) {
                (Some(arg), _) => arg,
                (None, Some(default)) => self.expr(default)?,
                (None, None) => return Err(self.unsupported(span, "a call without one of its arguments")),
            };
            let value = self.hold("argument", value, &mut stmts);
            if let ExprKind::Local(name) = &value.kind {
                self.stands_for.push((param.name, name.clone()));
            }
            held.push(Some(value));
        }
        let of = |n: &&Named| asks.iter().any(|a| n.state() == Some(a.state));
        let entries = self.entries_of(d.entries.iter().filter(of), &mut stmts)?;
        self.stands_for = callers;
        for (state, path) in &entries {
            self.must_be_named(*state, path, span, &mut stmts);
        }
        let call = Expr::new(ExprKind::CallRule { rule, args: held }, ty.clone(), span);
        stmts.push(Stmt::new(StmtKind::Return(Some(call)), span));
        self.reset(mark);
        Ok(ExprKind::Block(Block { stmts, ty, span }))
    }

    fn must_be_named(&mut self, state: StateId, path: &[Part], at: Span, stmts: &mut Vec<Stmt>) {
        let names =
            self.names.entries.iter().filter(|(s, _)| *s == state).filter_map(|(_, name)| holds(name, path, at));
        let is_named = names
            .reduce(|a, b| logic(Logic::Or, a, b))
            .unwrap_or_else(|| Expr::new(ExprKind::Bool(false), LTy::Bool, at));
        let number = |n| Box::new(Expr::new(ExprKind::Int(n), LTy::Int, at));
        let value = ExprKind::If { cond: Box::new(is_named), then: number(1), els: number(0) };
        let kind = StmtKind::Let {
            name: self.name("named"),
            mutable: false,
            ty: LTy::Int,
            check: Some(DTy::Range { lo: 1, hi: 1, inclusive: true }),
            value: Expr::new(value, LTy::Int, at),
        };
        stmts.push(Stmt::new(kind, at));
    }
}

/// Whether what `path` leads to is the entry `name` or in it. `None`: it is not, whatever the keys are.
fn holds(name: &[Part], path: &[Part], at: Span) -> Option<Expr> {
    let mut all: Option<Expr> = None;
    for (i, part) in name.iter().enumerate() {
        let same = match (part, path.get(i)?) {
            (Part::Field(a), Part::Field(b)) if a == b => continue,
            (Part::Key(a, a_fails), Part::Key(b, b_fails)) => {
                let lift =
                    |x: &Expr, fails: bool| if fails || !(*a_fails || *b_fails) { x.clone() } else { some(x.clone()) };
                let kind = ExprKind::Prim {
                    op: Prim::Eq,
                    args: vec![lift(b, *b_fails), lift(a, *a_fails)],
                    fits: false,
                    divides: false,
                };
                let same = Expr::new(kind, LTy::Bool, at);
                if *b_fails { logic(Logic::Or, is_none(b, at), same) } else { same }
            }
            _ => return None,
        };
        all = Some(match all {
            Some(all) => logic(Logic::And, all, same),
            None => same,
        });
    }
    all
}

fn logic(op: Logic, left: Expr, right: Expr) -> Expr {
    let span = left.span;
    Expr::new(ExprKind::Logic { op, left: Box::new(left), right: Box::new(right) }, LTy::Bool, span)
}

/// A key that failed names no entry, so there is none to be named here.
fn is_none(x: &Expr, at: Span) -> Expr {
    let none = Expr::new(ExprKind::None, x.ty.clone(), at);
    Expr::new(ExprKind::Prim { op: Prim::Eq, args: vec![x.clone(), none], fits: false, divides: false }, LTy::Bool, at)
}

fn some(x: Expr) -> Expr {
    let (ty, span) = (LTy::option(x.ty.clone()), x.span);
    Expr::new(ExprKind::Some(Box::new(x)), ty, span)
}

/// `Some(x)`, or `none` when `x` fails.
fn or_none(x: Expr) -> Expr {
    let x = some(x);
    let (ty, span) = (x.ty.clone(), x.span);
    let none = Expr::new(ExprKind::None, ty.clone(), span);
    Expr::new(ExprKind::Else { value: Box::new(x), fallback: Box::new(none), unwrap: false }, ty, span)
}

/// Whether `x` always has a value, or stops the run: it cannot fail.
fn is_total(x: &Expr) -> bool {
    match &x.kind {
        ExprKind::Unit | ExprKind::Bool(_) | ExprKind::Int(_) | ExprKind::Text(_) | ExprKind::Local(_) => true,
        ExprKind::Const(_) | ExprKind::State(_) | ExprKind::Variant { .. } => true,
        ExprKind::Construct { args, .. } => args.iter().flatten().all(is_total),
        ExprKind::Tuple(items) => items.iter().all(is_total),
        _ => false,
    }
}
