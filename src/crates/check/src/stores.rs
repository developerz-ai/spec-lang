//! `W-LINT-IDLE` for a value that a `var` gets and that is gone before anything reads it. The body is read from its end:
//! at each place it is known which names something behind it still reads.
//!
//! A `var` that a lambda or a block used as a value speaks of is left out, for when those run is another question. That of
//! which nothing is ever read is `W-LINT-UNUSED-LOCAL`, and a write that the next one replaces `E-VACUOUS`.

use spec_lang_diag::Diag;
use spec_lang_ir::visit::{walk_expr, walk_stmts_in_expr};
use spec_lang_ir::{
    Block, Body, DeclRef, Expect, Expr, ExprKind, MutOp, Place, PlaceRoot, PlaceStep, Program, Stmt, StmtKind,
};
use spec_lang_syntax::Span;
use std::collections::BTreeSet;

pub(crate) fn stores(p: &Program, out: &mut Vec<Diag>) {
    for d in p.own() {
        let body = match d {
            DeclRef::Fn(f) => own_block(&p.func(f).body),
            DeclRef::Rule(r) => own_block(&p.rule(r).body),
            DeclRef::Test(t) => Some(&p.test(t).body),
            _ => None,
        };
        let Some(body) = body else { continue };
        let mut vars = BTreeSet::new();
        each_stmt(body, &mut |s| {
            if let StmtKind::Let { name, mutable: true, .. } = &s.kind {
                vars.insert(name.as_str());
            }
        });
        if vars.is_empty() {
            continue;
        }
        let mut of = Stores { p, vars, lost: Vec::new(), read: BTreeSet::new(), tells: true };
        if of.is_open(body) {
            continue;
        }
        of.block(body, &mut BTreeSet::new());
        let decl = p.qualified(p.info(d));
        let Stores { lost, read, .. } = of;
        for (name, span) in lost.into_iter().rev().filter(|(name, _)| read.contains(name)) {
            let what = format!("nothing reads this value of `{name}`");
            out.push(Diag::warning("W-LINT-IDLE", span, what).with_decl(decl.clone()));
        }
    }
}

fn own_block(body: &Body) -> Option<&Block> {
    if let ExprKind::Block(b) = &body.expr()?.kind { Some(b) } else { None }
}

fn each_stmt<'p>(b: &'p Block, f: &mut impl FnMut(&'p Stmt)) {
    for s in &b.stmts {
        f(s);
        match &s.kind {
            StmtKind::For { body, .. } | StmtKind::While { body, .. } => each_stmt(body, f),
            StmtKind::If { then, els, .. } => {
                [Some(then), els.as_ref()].into_iter().flatten().for_each(|b| each_stmt(b, f))
            }
            StmtKind::Match { arms, .. } => arms.iter().for_each(|a| each_stmt(&a.body, f)),
            _ => {}
        }
    }
}

struct Stores<'p> {
    p: &'p Program,
    /// The `var`s it speaks about.
    vars: BTreeSet<&'p str>,
    lost: Vec<(&'p str, Span)>,
    /// Those of which something reads some value.
    read: BTreeSet<&'p str>,
    /// Not while a loop is only looked through for what its next turn reads.
    tells: bool,
}

/// The names that something behind still reads, each by `All`, and by `Entry` those of which it only has to have an entry.
type Live<'p> = BTreeSet<(&'p str, Need)>;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Need {
    All,
    Entry,
}

impl<'p> Stores<'p> {
    /// Whether the body has a hole. Leaves out the `var`s that a lambda or a block used as a value speaks of.
    fn is_open(&mut self, body: &'p Block) -> bool {
        let mut open = false;
        let mut inner = BTreeSet::new();
        each_stmt(body, &mut |s| {
            for e in exprs(s) {
                walk_expr(self.p, e, &mut |x| {
                    open |= matches!(x.kind, ExprKind::Hole { .. });
                    if matches!(x.kind, ExprKind::Lambda(_) | ExprKind::Block(_)) {
                        inner.extend(names_in(self.p, x));
                    }
                });
            }
        });
        self.vars.retain(|v| !inner.contains(v));
        open
    }

    fn block(&mut self, b: &'p Block, live: &mut Live<'p>) {
        b.stmts.iter().rev().for_each(|s| self.stmt(s, live));
    }

    fn stmt(&mut self, s: &'p Stmt, live: &mut Live<'p>) {
        match &s.kind {
            StmtKind::Let { name, mutable, value, .. } => {
                if *mutable {
                    self.write(name, value.span, live, Need::Entry);
                }
                gone(name, live);
                self.reads(value, live);
            }
            StmtKind::Assign { place, value } => {
                // A write of a part leaves the rest as it is, and `xs[0] = x` fails where there is none.
                let is_entry = place.path.iter().any(|x| matches!(x, PlaceStep::Index(_)));
                self.place(place, s.span, live, if is_entry { Need::All } else { Need::Entry });
                if let (PlaceRoot::Local { name, .. }, []) = (&place.root, place.path.as_slice()) {
                    gone(name, live);
                } else if is_entry {
                    self.needs(place, live, Need::Entry);
                }
                self.reads(value, live);
            }
            StmtKind::Mutate { place, op, args } => {
                self.place(place, s.span, live, Need::Entry);
                // What is added at the end asks nothing of what is there.
                if *op != MutOp::Push {
                    self.needs(place, live, Need::All);
                }
                args.iter().for_each(|x| self.reads(x, live));
            }
            StmtKind::MemberCall { place, args, .. } => {
                self.touch(place, live);
                args.iter().for_each(|a| self.reads(&a.value, live));
            }
            StmtKind::Return(e) => {
                live.clear();
                e.iter().for_each(|e| self.reads(e, live));
            }
            StmtKind::Expr(e) => {
                if matches!(e.kind, ExprKind::Fail(_)) {
                    live.clear();
                }
                self.reads(e, live);
            }
            StmtKind::Assert(e) => self.reads(e, live),
            StmtKind::Expect { subject, expect } => {
                match expect {
                    Expect::Value(e) => self.reads(e, live),
                    Expect::Fail(f) => f.args.iter().flatten().for_each(|e| self.reads(e, live)),
                }
                self.reads(subject, live);
            }
            StmtKind::If { cond, then, els } => {
                let mut other = live.clone();
                self.block(then, live);
                els.iter().for_each(|b| self.block(b, &mut other));
                live.extend(other);
                self.reads(cond, live);
            }
            StmtKind::Match { scrutinee, arms } => {
                let behind = std::mem::take(live);
                for a in arms {
                    let mut arm = behind.clone();
                    self.block(&a.body, &mut arm);
                    live.extend(arm);
                }
                self.reads(scrutinee, live);
            }
            StmtKind::For { iter, body, .. } => {
                self.turns(body, None, live);
                self.reads(iter, live);
            }
            StmtKind::While { cond, body } => self.turns(body, Some(cond), live),
        }
    }

    /// A loop: what stands behind it, and what its next turn reads, is read behind each turn.
    fn turns(&mut self, body: &'p Block, cond: Option<&'p Expr>, live: &mut Live<'p>) {
        cond.iter().for_each(|c| self.reads(c, live));
        let tells = std::mem::replace(&mut self.tells, false);
        loop {
            let mut turn = live.clone();
            self.block(body, &mut turn);
            cond.iter().for_each(|c| self.reads(c, &mut turn));
            let known = live.len();
            live.extend(turn);
            if live.len() == known {
                break;
            }
        }
        self.tells = tells;
        if tells {
            self.block(body, &mut live.clone());
        }
    }

    /// A write of all of a `var`, or of a part of it, for whatever needs that much.
    fn place(&mut self, place: &'p Place, span: Span, live: &mut Live<'p>, least: Need) {
        if let PlaceRoot::Local { name, .. } = &place.root {
            self.write(name, span, live, least);
        }
        self.keys(place, live);
    }

    fn write(&mut self, name: &'p str, span: Span, live: &Live<'p>, least: Need) {
        let is_needed = [Need::All, least].into_iter().any(|need| live.contains(&(name, need)));
        if self.tells && self.vars.contains(name) && !is_needed {
            self.lost.push((name, span));
        }
    }

    fn touch(&mut self, place: &'p Place, live: &mut Live<'p>) {
        self.needs(place, live, Need::All);
        if let PlaceRoot::Local { name, .. } = &place.root {
            self.read.insert(name);
        }
        self.keys(place, live);
    }

    /// What was there before decides what this does, though nobody reads it.
    fn needs(&self, place: &'p Place, live: &mut Live<'p>, need: Need) {
        if let PlaceRoot::Local { name, .. } = &place.root {
            live.insert((name, need));
        }
    }

    fn keys(&mut self, place: &'p Place, live: &mut Live<'p>) {
        for step in &place.path {
            if let PlaceStep::Index(e) = step {
                self.reads(e, live);
            }
        }
    }

    fn reads(&mut self, e: &'p Expr, live: &mut Live<'p>) {
        let names = names_in(self.p, e);
        self.read.extend(&names);
        live.extend(names.into_iter().map(|name| (name, Need::All)));
    }
}

/// Before a write of all of it nobody needs what was there.
fn gone<'p>(name: &'p str, live: &mut Live<'p>) {
    live.retain(|(x, _)| *x != name);
}

/// The locals that an expression speaks of, those too that it lends or that a statement in it writes.
fn names_in<'p>(p: &'p Program, e: &'p Expr) -> Vec<&'p str> {
    let mut out: Vec<&'p str> = Vec::new();
    let root =
        |place: &'p Place| if let PlaceRoot::Local { name, .. } = &place.root { Some(name.as_str()) } else { None };
    walk_expr(p, e, &mut |x| match &x.kind {
        ExprKind::Local(name) => out.push(name),
        ExprKind::Take { name, .. } => out.push(name),
        ExprKind::Borrow { place, .. } | ExprKind::Atomic { place, .. } => {
            out.extend(root(place));
        }
        _ => {}
    });
    walk_stmts_in_expr(p, e, &mut |s| match &s.kind {
        StmtKind::Assign { place, .. } | StmtKind::Mutate { place, .. } | StmtKind::MemberCall { place, .. } => {
            out.extend(root(place));
        }
        _ => {}
    });
    out
}

/// The expressions of a statement, and not those of the statements in it.
fn exprs(s: &Stmt) -> Vec<&Expr> {
    match &s.kind {
        StmtKind::Let { value, .. } => vec![value],
        StmtKind::Assign { value, .. } => vec![value],
        StmtKind::Mutate { args, .. } => args.iter().collect(),
        StmtKind::MemberCall { args, .. } => args.iter().map(|a| &a.value).collect(),
        StmtKind::Expr(e) | StmtKind::Assert(e) => vec![e],
        StmtKind::Return(e) => e.iter().collect(),
        StmtKind::For { iter, .. } => vec![iter],
        StmtKind::While { cond, .. } | StmtKind::If { cond, .. } => vec![cond],
        StmtKind::Match { scrutinee, .. } => vec![scrutinee],
        StmtKind::Expect { subject, expect } => match expect {
            Expect::Value(e) => vec![subject, e],
            Expect::Fail(f) => [subject].into_iter().chain(f.args.iter().flatten()).collect(),
        },
    }
}
