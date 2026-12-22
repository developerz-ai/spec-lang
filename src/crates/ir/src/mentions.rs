//! What a declaration mentions: the constants it reaches, the whole numbers, the lengths of time and the texts written in
//! it and in everything it reaches. A program breaks near the values it is written with, so a check draws near them.

use crate::expr::*;
use crate::ids::{ConstId, DeclRef, ExprId};
use crate::laws::start_rules;
use crate::num::{Num, Suffix};
use crate::program::*;
use crate::refs::{Phase, Target, refs_of, world_reads};
use crate::ty::Ty;
use crate::visit::{claims_in, exprs_of, types_of, walk_block, walk_expr, walk_stmts_in_block, walk_stmts_in_expr};
use std::collections::BTreeSet;

/// Each list ascending, each item once.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Mentions {
    /// The constants with a written type.
    pub consts: Vec<ConstId>,
    pub ints: Vec<i128>,
    /// Lengths of time, in nanoseconds.
    pub times: Vec<i128>,
    /// By code point; the empty text is not one, and none is longer than [`LONGEST`].
    pub texts: Vec<String>,
}

/// The code points of the longest text that counts: a sentence for a person is not a value.
const LONGEST: usize = 24;

/// What `d` and every declaration it reaches mention; a law reaches the rules that may build its start worlds too, and
/// those its trace causes. The rows of a `@cases` are examples of a declaration, not part of it: they do not count, and
/// neither does what only they reach.
pub fn mentions(p: &Program, d: DeclRef) -> Mentions {
    let mut found = Found { p, ints: BTreeSet::new(), times: BTreeSet::new(), texts: BTreeSet::new() };
    let mut todo = vec![d];
    if let DeclRef::Law(l) = d
        && let Some((_, set)) = p.law(l).trace()
    {
        todo.extend(start_rules(p, set).into_iter().chain(p.caused_by(set)).map(DeclRef::Rule));
    }
    let mut seen: BTreeSet<DeclRef> = todo.iter().copied().collect();
    while let Some(d) = todo.pop() {
        found.decl(d);
        let refs = refs_of(p, d).into_iter().filter(|r| r.phase != Phase::Cases).filter_map(|r| match r.to {
            Target::Decl(to) => Some(to),
            Target::Out => None,
        });
        for to in refs.chain(world_reads(p, d).into_iter().map(DeclRef::State)) {
            if seen.insert(to) {
                todo.push(to);
            }
        }
    }
    let consts = seen.into_iter().filter_map(|d| match d {
        DeclRef::Const(c) if p.constant(c).ty.is_some() => Some(c),
        _ => None,
    });
    Mentions {
        consts: consts.collect(),
        ints: found.ints.into_iter().collect(),
        times: found.times.into_iter().collect(),
        texts: found.texts.into_iter().collect(),
    }
}

struct Found<'p> {
    p: &'p Program,
    ints: BTreeSet<i128>,
    times: BTreeSet<i128>,
    texts: BTreeSet<String>,
}

impl Found<'_> {
    fn decl(&mut self, d: DeclRef) {
        let p = self.p;
        let cases: &[Case] = match d {
            DeclRef::Fn(f) => &p.func(f).cases,
            DeclRef::Test(t) => &p.test(t).cases,
            _ => &[],
        };
        let rows: BTreeSet<ExprId> = cases.iter().flat_map(row).map(|e| e.id).collect();
        exprs_of(p, d).into_iter().filter(|e| !rows.contains(&e.id)).for_each(|e| self.expr(e));
        if let DeclRef::Test(t) = d {
            let body = &p.test(t).body;
            walk_block(p, body, &mut |e| self.one(e));
            walk_stmts_in_block(p, body, &mut |s| self.stmt(s));
        }
        types_of(p, d).into_iter().for_each(|t| self.ty(t));
    }

    fn ty(&mut self, t: &Ty) {
        if let Ty::Range(r) = t
            && let Ok((lo, hi)) = r.whole()
        {
            match r.base {
                Ty::Int => self.ints.extend([lo, hi]),
                Ty::Time => self.times.extend([lo, hi]),
                _ => {}
            }
        }
        t.inside().into_iter().for_each(|t| self.ty(t));
        let mut claims = Vec::new();
        if let Ty::Where(..) = t {
            claims_in(t, &mut claims);
        }
        claims.into_iter().for_each(|c| self.expr(&self.p.claim(c).expr));
    }

    fn expr(&mut self, e: &Expr) {
        let p = self.p;
        walk_expr(p, e, &mut |e| self.one(e));
        walk_stmts_in_expr(p, e, &mut |s| self.stmt(s));
    }

    fn stmt(&mut self, s: &Stmt) {
        if let StmtKind::Match { arms, .. } = &s.kind {
            arms.iter().for_each(|a| self.pattern(&a.pattern));
        }
    }

    fn one(&mut self, e: &Expr) {
        match &e.kind {
            ExprKind::Int(n) => _ = self.ints.insert(*n),
            ExprKind::Num(n) => self.times.extend(nanos(n)),
            ExprKind::Unary(UnOp::Neg, x) => match &x.kind {
                ExprKind::Int(n) => _ = self.ints.insert(-n),
                ExprKind::Num(n) => self.times.extend(nanos(n).map(|n| -n)),
                _ => {}
            },
            ExprKind::Text(t) => self.text(t),
            ExprKind::Interp(parts) => parts.iter().for_each(|part| {
                if let InterpPart::Lit(t) = part {
                    self.text(t);
                }
            }),
            ExprKind::Is { pattern, .. } => self.pattern(pattern),
            ExprKind::Match { arms, .. } => arms.iter().for_each(|a| self.pattern(&a.pattern)),
            _ => {}
        }
    }

    fn pattern(&mut self, p: &Pattern) {
        match p {
            Pattern::Range { lo, hi, .. } => {
                for end in [lo, hi] {
                    match nanos(end) {
                        Some(n) => _ = self.times.insert(n),
                        None => self.ints.extend(end.whole()),
                    }
                }
            }
            Pattern::Variant { args, .. }
            | Pattern::Record { args, .. }
            | Pattern::Failure { args, .. }
            | Pattern::Call { args, .. } => {
                args.iter().for_each(|a| self.pattern(&a.pattern));
            }
            Pattern::Tuple(ps, _) => ps.iter().for_each(|p| self.pattern(p)),
            // The walk over expressions comes by it.
            Pattern::Value(_) | Pattern::Wild | Pattern::Bind(_) => {}
        }
    }

    fn text(&mut self, t: &str) {
        if !t.is_empty() && t.chars().count() <= LONGEST {
            self.texts.insert(t.to_string());
        }
    }
}

/// The nanoseconds of a length of time.
fn nanos(n: &Num) -> Option<i128> {
    n.whole().ok().filter(|_| matches!(n.suffix, Suffix::Time(_)))
}

fn row(c: &Case) -> impl Iterator<Item = &Expr> {
    let want = match &c.expect {
        Expect::Value(e) => vec![e],
        Expect::Fail(f) => f.args.iter().flatten().collect(),
    };
    c.args.iter().flatten().chain(want)
}
