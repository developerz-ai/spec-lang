//! What a check says that the hole has to give, each time that it comes there: a row of the table of its own `fn`, and
//! the steps of a test that call its declaration. They are read, not run, so nothing has to stand at the hole for it.

use crate::examples::Want;
use crate::hole::{Hole, Stands};
use spec_lang_engine::{Env, Interp, Value};
use spec_lang_ir::refs::decl_refs;
use spec_lang_ir::visit::{walk_expr, walk_stmt};
use spec_lang_ir::*;
use spec_lang_testing::{Check, Table};
use spec_lang_types::{Checked, ErrorName};

/// A test begins in the end of another, and that in one of a third, so far at most.
const DEEP: u32 = 8;

pub(crate) struct Teller<'a, 'p> {
    pub(crate) program: &'p Checked,
    pub(crate) hole: &'a Hole,
    pub(crate) base: &'a Interp<'p>,
    /// Which declarations could come to the hole.
    pub(crate) leans: &'a dyn Fn(DeclRef) -> bool,
}

#[derive(Debug, Default)]
pub(crate) struct Said {
    /// One for each time that a run of the check comes to the hole, from the first on.
    pub(crate) wants: Vec<Want>,
    /// So many of them are of the test it begins in.
    pub(crate) before: usize,
    /// Whether a run does not come there more often.
    is_whole: bool,
}

impl Said {
    /// What the hole gives so that a run goes on to where the next one is wanted. After what nobody says a clause holds:
    /// the worlds that come then may never be, and still tell terms apart.
    pub(crate) fn answers(self, hole: &Hole) -> Vec<Value> {
        let gives = |want| if let Want::Gives(v) = want { Some(v) } else { None };
        let known = self.wants.len();
        let mut all: Vec<Value> = self.wants.into_iter().map_while(gives).collect();
        if hole.stands == Stands::Guard && !self.is_whole && all.len() == known {
            all.extend([const { Value::Bool(true) }; 3]);
        }
        all
    }
}

impl Teller<'_, '_> {
    pub(crate) fn said(&self, check: Check) -> Said {
        let p = &self.program.prog;
        if self.hole.stands == Stands::Inside {
            return Said::default();
        }
        match check {
            Check::Row(Table::Fn(f), i) if DeclRef::Fn(f) == self.hole.decl => {
                let expect = p.func(f).cases.get(i).map(|row| &row.expect);
                Said { wants: expect.and_then(|e| self.want(Some(e))).into_iter().collect(), ..Said::default() }
            }
            Check::Test(t) => self.steps(t, DEEP),
            _ => Said::default(),
        }
    }

    fn steps(&self, t: TestId, deep: u32) -> Said {
        let p = &self.program.prog;
        let test = p.test(t);
        let mut said = Said::default();
        for given in &test.given {
            match given {
                Given::Test { test, .. } if (self.leans)(DeclRef::Test(*test)) => {
                    let parent = if deep > 0 { self.steps(*test, deep - 1) } else { Said::default() };
                    said.wants.extend(parent.wants);
                    said.before = said.wants.len();
                    if !parent.is_whole {
                        return said;
                    }
                }
                Given::Do { call, .. } if self.calls(|e| walk_expr(p, call, e)) > 0 => return said,
                _ => {}
            }
        }
        for s in &test.body.stmts {
            let comes = self.calls(|e| walk_stmt(p, s, e));
            if comes == 0 {
                continue;
            }
            let expect = match &s.kind {
                StmtKind::Expect { subject, expect } if comes == 1 && self.is_call(subject) => Some(expect),
                StmtKind::Expr(e) if comes == 1 && self.is_call(e) => None,
                _ => return said,
            };
            if let Some(Expect::Fail(f)) = expect {
                match self.is_refused_before(&f.error.name) {
                    Some(true) => continue,
                    Some(false) => {}
                    None => return said,
                }
            }
            let Some(want) = self.want(expect) else { return said };
            said.wants.push(want);
            if !self.comes_once() {
                return said;
            }
        }
        said.is_whole = true;
        said
    }

    fn called(e: &Expr) -> Option<DeclRef> {
        match &e.kind {
            ExprKind::Call { callee: Callee::Fn(f), .. } => Some(DeclRef::Fn(*f)),
            ExprKind::Call { callee: Callee::Rule(r), .. } => Some(DeclRef::Rule(*r)),
            _ => None,
        }
    }

    fn is_call(&self, e: &Expr) -> bool {
        Self::called(e) == Some(self.hole.decl)
    }

    /// How many calls there are of what could come to the hole.
    fn calls(&self, walk: impl FnOnce(&mut dyn FnMut(&Expr))) -> usize {
        let mut comes = 0;
        walk(&mut |e| comes += usize::from(Self::called(e).is_some_and(self.leans)));
        comes
    }

    /// Whether each call comes to the hole once and leaves the world as it would with a body there: what a rule does
    /// nobody knows while its body is the hole.
    fn comes_once(&self) -> bool {
        let p = &self.program.prog;
        let is_plain = match self.hole.decl {
            DeclRef::Fn(_) => true,
            DeclRef::Rule(r) => {
                let r = p.rule(r);
                self.hole.stands == Stands::Guard && r.idempotent.is_none() && r.triggers.is_empty()
            }
            _ => false,
        };
        let refs = decl_refs(p);
        is_plain && !refs.get(&self.hole.decl).is_some_and(|to| to.iter().any(|d| (self.leans)(*d)))
    }

    /// What the hole gives in a call that comes to it, and of which this is expected.
    fn want(&self, expect: Option<&Expect>) -> Option<Want> {
        if self.hole.stands == Stands::Guard {
            let holds = match expect {
                Some(Expect::Fail(f)) => self.holds_at_refusal(&f.error.name)?,
                _ => true,
            };
            return Some(Want::Gives(Value::Bool(holds)));
        }
        let mut it = self.base.aside();
        match expect? {
            Expect::Value(e) if self.is_of_values(e) => it.eval_closed(e).ok().map(Want::Gives),
            Expect::Value(_) => None,
            Expect::Fail(f) => {
                let failure = it.failure(&mut Env::default(), f).ok()?;
                Some(Want::Fails(failure.name.clone(), failure.data.clone()))
            }
        }
    }

    /// Whether it is the same in every world.
    fn is_of_values(&self, e: &Expr) -> bool {
        let mut is_same = true;
        walk_expr(&self.program.prog, e, &mut |e| {
            is_same &= !matches!(e.kind, ExprKind::State(_) | ExprKind::EffectRead(_));
        });
        is_same
    }

    /// The clauses of the declaration in the order they are asked, and how many of them are asked before the hole.
    fn clauses(&self) -> (Vec<&Guard>, usize) {
        let p = &self.program.prog;
        let all: Vec<&Guard> = match self.hole.decl {
            DeclRef::Fn(f) => p.func(f).access.iter().collect(),
            DeclRef::Rule(r) => p.rule(r).clauses().map(|(_, clause)| clause).collect(),
            _ => Vec::new(),
        };
        let before = all.iter().position(|c| c.cond.span == self.hole.at).unwrap_or(all.len());
        (all, before)
    }

    /// Whether the body of the declaration can fail with `error`. What stands at a hole may fail with anything.
    fn body_fails(&self, error: &str) -> bool {
        let p = &self.program.prog;
        let is_it = |e: &ErrorName| match e {
            ErrorName::Name(name) => name == error,
            ErrorName::Type(t) => p.ty(*t).info.name == error,
        };
        let body = match self.hole.decl {
            DeclRef::Fn(f) => p.func(f).body.expr(),
            DeclRef::Rule(r) => p.rule(r).body.expr(),
            _ => None,
        };
        let mut found = false;
        if let Some(body) = body {
            walk_expr(p, body, &mut |e| {
                found |= match &e.kind {
                    ExprKind::Hole { .. } => true,
                    ExprKind::Fail(f) => f.error.name == error,
                    _ => Self::called(e)
                        .and_then(|d| self.program.typed.fails.get(&d))
                        .is_some_and(|all| all.iter().any(is_it)),
                };
            });
        }
        found
    }

    /// Whether a call that is refused with `error` was refused by a clause before the hole, and never came there.
    /// `None` where nobody can tell.
    fn is_refused_before(&self, error: &str) -> Option<bool> {
        let (all, before) = self.clauses();
        let (before, behind) = all.split_at(before);
        let of = |clauses: &[&Guard]| clauses.iter().any(|c| c.error.error.name == error);
        match (of(before), of(behind) || self.body_fails(error)) {
            (true, true) => None,
            (is_before, _) => Some(is_before),
        }
    }

    /// Whether the clause at the hole held when a call that came to it was refused with `error`. It did when it fails
    /// with another; it did not when nothing behind it fails with the same.
    fn holds_at_refusal(&self, error: &str) -> Option<bool> {
        let (all, before) = self.clauses();
        let (own, behind) = all.get(before..)?.split_first()?;
        if own.error.error.name != error {
            return Some(true);
        }
        let is_elsewhere = behind.iter().any(|c| c.error.error.name == error) || self.body_fails(error);
        (!is_elsewhere).then_some(false)
    }
}
