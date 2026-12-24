//! What a check waits for in vain: what stands behind a premise no run met was never asked, and a check that asked
//! nothing holds whatever the program does.

use crate::plan::Check;
use spec_lang_engine::watch::{Came, place};
use spec_lang_ir::visit::{exprs_of, walk_block, walk_expr, walk_stmts_in_block};
use spec_lang_ir::{BinOp, Expr, ExprKind, LambdaBody, Program, StmtKind};
use spec_lang_syntax::Span;

/// What a check cannot ask without.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Waits {
    /// The left of an `implies`: it has to be true.
    Implies,
    /// What a test asserts or expects: a run has to get there.
    Reached,
}

/// One place where a check waits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Premise {
    pub waits: Waits,
    pub at: Span,
    /// What is not asked without it.
    then: Span,
}

/// Every premise in the text of a test or a law, in its order. A row of a table has none.
pub(crate) fn premises(p: &Program, check: Check) -> Vec<Premise> {
    let mut found = Vec::new();
    let implies = |e: &Expr| match &e.kind {
        ExprKind::Binary(BinOp::Implies, l, r) => Some(Premise { waits: Waits::Implies, at: l.span, then: r.span }),
        _ => None,
    };
    match check {
        Check::Row(..) => return found,
        Check::Test(t) | Check::Property(t) => {
            let body = &p.test(t).body;
            walk_block(p, body, &mut |e| found.extend(implies(e)));
            walk_stmts_in_block(p, body, &mut |s| {
                if let StmtKind::Assert(e) | StmtKind::Expect { subject: e, .. } = &s.kind {
                    found.push(Premise { waits: Waits::Reached, at: e.span, then: e.span });
                }
            });
        }
        Check::Law(_) => {}
    }
    exprs_of(p, check.decl()).into_iter().for_each(|e| walk_expr(p, e, &mut |e| found.extend(implies(e))));
    found.sort_by_key(|q| (q.at.lo, q.at.hi, q.waits));
    found.dedup();
    found
}

/// The text in which the premises of a check stand. What a kind gives is written in its library, and the declaration is the
/// word of the program that asked for it.
pub(crate) fn text(p: &Program, check: Check) -> Span {
    let declared = p.info(check.decl()).span;
    let body = match check {
        Check::Row(..) => return declared,
        Check::Test(t) | Check::Property(t) => p.test(t).body.span,
        Check::Law(l) => p.law(l).body.span,
    };
    if is_inside(body, declared) { declared } else { body }
}

fn is_inside(a: Span, b: Span) -> bool {
    b.file == a.file && b.lo <= a.lo && a.hi <= b.hi
}

/// What the runs of a check came to of its premises.
pub(crate) struct Asked<'a> {
    p: &'a Program,
    check: Check,
    came: &'a Came,
}

impl<'a> Asked<'a> {
    pub(crate) fn of(p: &'a Program, check: Check, came: &'a Came) -> Self {
        Asked { p, check, came }
    }

    /// Whether some run found what is waited for there.
    fn is_met(&self, at: Span) -> bool {
        self.came.choices.get(&place(at)).is_some_and(|ways| ways.yes)
    }

    /// The premises no run met, by their number. Where one was not met, what stands behind it is not said too.
    pub(crate) fn unmet(&self) -> Vec<u32> {
        let all = premises(self.p, self.check);
        let never: Vec<(u32, Premise)> = (0u32..).zip(all).filter(|(_, q)| !self.is_met(q.at)).collect();
        let behind = |i: u32, q: &Premise| never.iter().any(|(j, other)| *j != i && is_inside(q.at, other.then));
        never.iter().filter(|(i, q)| !behind(*i, q)).map(|(i, _)| *i).collect()
    }

    /// Whether some run asked anything at all.
    pub(crate) fn anything(&self) -> bool {
        match self.check {
            Check::Row(..) => true,
            Check::Law(l) => self.is_asked(&self.p.law(l).body),
            Check::Test(t) | Check::Property(t) => {
                let (mut says_something, mut asked) = (false, false);
                walk_stmts_in_block(self.p, &self.p.test(t).body, &mut |s| match &s.kind {
                    // A call that is refused fails the test.
                    StmtKind::Expr(e) => asked |= calls(e),
                    StmtKind::Assert(e) => {
                        says_something = true;
                        asked |= self.is_met(e.span) && self.is_asked(e);
                    }
                    StmtKind::Expect { subject, .. } => {
                        says_something = true;
                        asked |= self.is_met(subject.span);
                    }
                    _ => {}
                });
                asked || !says_something
            }
        }
    }

    /// Whether more was asked of `e` than premises that were not met.
    fn is_asked(&self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Binary(BinOp::And, a, b) => self.is_asked(a) || self.is_asked(b),
            ExprKind::Binary(BinOp::Implies, l, r) => self.is_met(l.span) && self.is_asked(r),
            ExprKind::Method { name, args, .. } if name == "all" => match args.first().map(|a| &a.value.kind) {
                Some(ExprKind::Lambda(says)) => match &self.p.lambda(*says).body {
                    LambdaBody::Expr(body) => self.is_asked(body),
                    LambdaBody::Block(_) => true,
                },
                _ => true,
            },
            _ => true,
        }
    }
}

/// Whether a statement calls something, whichever way it goes. What stands in a block is a statement of its own.
fn calls(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Match { arms, .. } => arms.iter().any(|a| calls(&a.value)),
        ExprKind::If { then, els, .. } => calls(then) || calls(els),
        ExprKind::Block(_) | ExprKind::Unit => false,
        _ => true,
    }
}
