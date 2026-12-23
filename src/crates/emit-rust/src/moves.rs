//! Which reads of a local give the value away: its last reads (`facts::LastReads`), but for those at which Rust still
//! holds a reference into the local. Every other read that keeps the value copies it.

use spec_lang_lir::facts::LastReads;
use spec_lang_lir::node::*;
use spec_lang_lir::{Body, LTy, Lir, walk};
use std::collections::{BTreeSet, HashSet};

type Names = BTreeSet<String>;

/// By address: the program is borrowed, so nothing in it can move or go.
#[derive(Debug)]
pub struct Moves(HashSet<*const Expr>);

impl Moves {
    pub fn of(lir: &Lir) -> Moves {
        let mut b = Bodies { last: LastReads::of(lir), out: HashSet::new() };
        let bodies = lir.fns.iter().map(|f| &f.body).chain(lir.rules.iter().map(|r| &r.body));
        bodies.filter_map(Body::expr).for_each(|e| b.expr(e, &Names::new()));
        Moves(b.out)
    }

    /// Whether `read`, an [`ExprKind::Local`], gives the value away.
    pub fn takes(&self, read: &Expr) -> bool {
        self.0.contains(&std::ptr::from_ref(read))
    }
}

struct Bodies<'l> {
    last: LastReads<'l>,
    out: HashSet<*const Expr>,
}

/// `held` and the locals that `parts` read, which what is printed for them may hold a reference into.
fn and<'l>(held: &Names, parts: impl IntoIterator<Item = &'l Expr>) -> Names {
    let mut all = held.clone();
    parts.into_iter().for_each(|e| all.extend(walk::locals(e).read));
    all
}

/// Whether the pattern gives a name to a part, which is lent.
fn names(p: &Pat) -> bool {
    p.steps.iter().any(|s| matches!(s, PatStep::Bind { .. }))
}

/// Whether the question names a part of what it asks about: `x is Some(y)`.
fn asks_by_name(cond: &Expr) -> bool {
    let mut found = false;
    walk::exprs(cond, &mut |e| found |= matches!(&e.kind, ExprKind::Is { pat, .. } if names(pat)));
    found
}

impl<'l> Bodies<'l> {
    /// One after the other in one Rust expression: a later one is evaluated while the earlier are held, unless each
    /// is a value of its own by then.
    fn row(&mut self, parts: &[&'l Expr], held: &Names, owned: bool) {
        let mut held = held.clone();
        for e in parts {
            self.expr(e, &held);
            if !owned && !matches!(e.ty, LTy::Int | LTy::Bool) {
                held = and(&held, [*e]);
            }
        }
    }

    fn expr(&mut self, e: &'l Expr, held: &Names) {
        match &e.kind {
            ExprKind::Local(n) => {
                if self.last.is_last(e) && !held.contains(n) {
                    self.out.insert(std::ptr::from_ref(e));
                }
            }
            ExprKind::Block(b) => self.block(b, held),
            // It runs later, and what it captures is no last read.
            ExprKind::Lambda(l) => match &l.body {
                LambdaBody::Expr(x) => self.expr(x, &Names::new()),
                LambdaBody::Block(b) => self.block(b, &Names::new()),
            },
            ExprKind::If { cond, then, els } => {
                self.expr(cond, held);
                let held = if asks_by_name(cond) { &and(held, [&**cond]) } else { held };
                self.expr(then, held);
                self.expr(els, held);
            }
            ExprKind::Match { scrutinee, arms } => {
                self.expr(scrutinee, held);
                let named = and(held, [&**scrutinee]);
                arms.iter().for_each(|a| self.expr(&a.value, if names(&a.pat) { &named } else { held }));
            }
            // By the time the fallback runs, the value is there or it is not.
            ExprKind::Else { value, fallback, .. } => {
                self.expr(value, held);
                self.expr(fallback, held);
            }
            _ => {
                let mut parts = Vec::new();
                walk::operands(e, &mut |x| parts.push(x));
                let owned = matches!(e.kind, ExprKind::Construct { .. } | ExprKind::Tuple(_) | ExprKind::List(_));
                self.row(&parts, held, owned);
            }
        }
    }

    fn block(&mut self, b: &'l Block, held: &Names) {
        b.stmts.iter().for_each(|s| self.stmt(s, held));
    }

    fn stmt(&mut self, s: &'l Stmt, held: &Names) {
        match &s.kind {
            StmtKind::Let { value, .. } => self.expr(value, held),
            StmtKind::Assign { place, value } => {
                let keys = walk::keys(place);
                self.row(&std::iter::once(value).chain(keys).collect::<Vec<_>>(), held, false);
            }
            StmtKind::Mutate { place, args, .. } => {
                self.row(&args.iter().chain(walk::keys(place)).collect::<Vec<_>>(), held, false);
            }
            StmtKind::Expr(e) | StmtKind::Assert(e) | StmtKind::Return(Some(e)) => self.expr(e, held),
            StmtKind::Return(None) => {}
            StmtKind::For { iter, body, .. } => {
                self.expr(iter, held);
                self.block(body, &and(held, [iter]));
            }
            StmtKind::While { cond, body } => {
                self.expr(cond, held);
                self.block(body, &and(held, [cond]));
            }
            StmtKind::If { cond, then, els } => {
                self.expr(cond, held);
                let held = if asks_by_name(cond) { &and(held, [cond]) } else { held };
                self.block(then, held);
                els.iter().for_each(|b| self.block(b, held));
            }
            StmtKind::Match { scrutinee, arms } => {
                self.expr(scrutinee, held);
                let named = and(held, [scrutinee]);
                arms.iter().for_each(|a| self.block(&a.body, if names(&a.pat) { &named } else { held }));
            }
            // A step of a test, which has no last read.
            StmtKind::Expect { .. } => {}
        }
    }
}
