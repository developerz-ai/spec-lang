//! Statements. A loop is looked at in one round, any one: what it writes has any value of its type before the round,
//! and any after the last.

use super::pattern::Of;
use super::{Encoder, Flow, Gone, Left, Local, R, Since, Sv, lost};
use crate::claim::End;
use crate::term::Terms;
use spec_lang_ir::{RuleId, StateId};
use spec_lang_lir::node::*;
use spec_lang_lir::walk;
use spec_lang_proof::{Bank, TermId};
use spec_lang_syntax::Span;
use std::collections::BTreeSet;
use std::rc::Rc;

/// A list written out with at most this many items is gone through item by item.
const UNROLLED: usize = 8;

impl<'l> Encoder<'l> {
    pub(super) fn stmts(&mut self, fl: &mut Flow<'l>, list: &'l [Stmt]) -> R<()> {
        for s in list {
            if fl.live == Terms::FALSE {
                return Ok(());
            }
            let (path, under) = (self.path.len(), self.under.len());
            match self.stmt(fl, s) {
                Err(Gone::Lost { span, what }) if self.asked.is_none() && !walk::returns(std::slice::from_ref(s)) => {
                    self.path.truncate(path);
                    self.under.truncate(under);
                    self.not_seen(span.or(Some(s.span)), what);
                    self.hidden += 1;
                    let mut states = BTreeSet::new();
                    self.written_stmt(s, &mut states);
                    self.forget(fl, &walk::assigned(std::slice::from_ref(s)), &states)?;
                    self.may_fail(fl)?;
                }
                r => r?,
            }
        }
        Ok(())
    }

    /// A block of statements; its locals end with it.
    fn scope(&mut self, fl: &mut Flow<'l>, b: &'l Block) -> R<()> {
        let mark = fl.locals.len();
        self.stmts(fl, &b.stmts)?;
        fl.locals.truncate(mark);
        Ok(())
    }

    fn stmt(&mut self, fl: &mut Flow<'l>, s: &'l Stmt) -> R<()> {
        let span = s.span;
        match &s.kind {
            StmtKind::Let { name, check, value, .. } => {
                let v = self.expr(fl, value)?;
                if fl.live == Terms::FALSE {
                    return Ok(());
                }
                if let Some(t) = check {
                    let v = self.term(&v)?;
                    let end = End::Stop { code: "E-CLAIM", span, says: format!("`{name}`: ") };
                    self.owed(fl, v, t, span, end, name)?;
                }
                fl.locals.push(Local { name: Rc::from(name.as_str()), value: v, check: check.as_ref() });
                Ok(())
            }
            StmtKind::Assign { place, value } => self.assign(fl, place, value, span),
            StmtKind::Mutate { place, op, args, was } => {
                let before = match was {
                    Some(was) => Some((&was.name, self.expr(fl, &was.read)?)),
                    None => None,
                };
                self.mutate(fl, place, *op, args, span)?;
                if let Some((name, value)) = before {
                    fl.locals.push(Local { name: Rc::from(name.as_str()), value, check: None });
                }
                Ok(())
            }
            StmtKind::Expr(e) => self.expr(fl, e).map(|_| ()),
            StmtKind::Return(v) => {
                let value = match v {
                    Some(e) => self.expr(fl, e)?,
                    None => Sv::T(self.sorts.unit),
                };
                if fl.live != Terms::FALSE {
                    fl.returns.push(Left { when: fl.live, value, locals: fl.locals.clone(), world: fl.world.clone() });
                    fl.live = Terms::FALSE;
                }
                Ok(())
            }
            StmtKind::Assert(_) | StmtKind::Expect { .. } => lost(span, "a step of a test"),
            StmtKind::For { var, iter, body, .. } => self.each_round(fl, var, iter, body),
            StmtKind::While { cond, body } => self.rounds(fl, cond, body, span),
            StmtKind::If { cond, then, els } => {
                let Some(c) = self.value(fl, cond)? else { return Ok(()) };
                self.branch(fl, c, |s, fl| s.scope(fl, then), |s, fl| els.as_ref().map_or(Ok(()), |b| s.scope(fl, b)))
            }
            StmtKind::Match { scrutinee, arms } => {
                let Some(v) = self.value(fl, scrutinee)? else { return Ok(()) };
                let of = self.looked_at(&Sv::T(v), &scrutinee.ty)?;
                self.stmt_arms(fl, &of, arms, span)
            }
        }
    }

    fn branch(
        &mut self,
        fl: &mut Flow<'l>,
        when: TermId,
        then: impl FnOnce(&mut Self, &mut Flow<'l>) -> R<()>,
        otherwise: impl FnOnce(&mut Self, &mut Flow<'l>) -> R<()>,
    ) -> R<()> {
        let unit = Sv::T(self.sorts.unit);
        let value = unit.clone();
        self.choose(fl, when, |s, fl| then(s, fl).map(|()| unit), |s, fl| otherwise(s, fl).map(|()| value))?;
        Ok(())
    }

    fn stmt_arms(&mut self, fl: &mut Flow<'l>, of: &Of, arms: &'l [StmtArm], span: Span) -> R<()> {
        let Some((arm, rest)) = arms.split_first() else {
            let end = End::Stop { code: "E-RUNTIME", span, says: "no arm matches".into() };
            self.claim(fl, Terms::FALSE, crate::claim::Kind::Arm, span, end, "match")?;
            fl.live = Terms::FALSE;
            return Ok(());
        };
        let mark = fl.locals.len();
        let (hit, bound) = self.matches(fl, of, &arm.pat)?;
        fl.locals.truncate(mark);
        self.branch(
            fl,
            hit,
            |s, fl| {
                fl.locals.extend(bound);
                s.scope(fl, &arm.body)?;
                fl.locals.truncate(mark);
                Ok(())
            },
            |s, fl| if fl.live == Terms::FALSE { Ok(()) } else { s.stmt_arms(fl, of, rest, span) },
        )
    }

    // ---- loops

    fn each_round(&mut self, fl: &mut Flow<'l>, var: &'l str, iter: &'l Expr, body: &'l Block) -> R<()> {
        let list = self.expr(fl, iter)?;
        if fl.live == Terms::FALSE {
            return Ok(());
        }
        let mark = fl.locals.len();
        let name: Rc<str> = Rc::from(var);
        if let Sv::T(t) = list
            && let Some(items) = self.items_of(t)?
            && items.len() <= UNROLLED
        {
            for x in items {
                if fl.live == Terms::FALSE {
                    break;
                }
                fl.locals.push(Local { name: name.clone(), value: Sv::T(x), check: None });
                self.scope(fl, body)?;
                fl.locals.truncate(mark);
            }
            return Ok(());
        }
        let view = self.view(&list, iter.span)?;
        let (view, member) = self.member(&view)?;
        self.under.push(view.member());
        let before = fl.place();
        let mut round = self.enter(fl, member)?;
        self.forget_for(&mut round, body)?;
        round.locals.push(Local { name, value: Sv::T(view.item), check: None });
        self.scope(&mut round, body)?;
        round.locals.truncate(mark);
        self.path.pop();
        self.under.pop();
        self.after_rounds(fl, &before, round, body)
    }

    fn rounds(&mut self, fl: &mut Flow<'l>, cond: &'l Expr, body: &'l Block, span: Span) -> R<()> {
        let before = fl.place();
        // Another round is another member of what is gone through.
        let nth = self.terms.var(Bank::INT)?;
        self.under.push(nth);
        let mut round = self.enter(fl, Terms::TRUE)?;
        self.forget_for(&mut round, body)?;
        let Some(goes_on) = self.value(&mut round, cond)? else {
            return lost(span, "a loop whose condition never has a value");
        };
        self.branch(&mut round, goes_on, |s, fl| s.scope(fl, body), |_, _| Ok(()))?;
        self.path.pop();
        self.under.pop();
        self.after_rounds(fl, &before, round, body)?;
        if fl.live == Terms::FALSE {
            return Ok(());
        }
        // It ended because the condition was false. What the condition claims was claimed above.
        let own = std::mem::replace(&mut self.own, false);
        let mut end = fl.place();
        let last = self.value(&mut end, cond);
        self.own = own;
        if let Some(last) = last? {
            let (ended, over) = (self.terms.not(last)?, end.live);
            fl.live = self.terms.and(&[fl.live, over, ended])?;
        }
        Ok(())
    }

    /// Where the code goes on after the last round of a loop, `round` being any one of them.
    fn after_rounds(&mut self, fl: &mut Flow<'l>, before: &Flow<'l>, round: Flow<'l>, body: &'l Block) -> R<()> {
        self.forget_for(fl, body)?;
        if !round.fails.is_empty() {
            self.may_fail(fl)?;
            // It failed in some round, whose writes are not known.
            if let Some(left) = fl.fails.last_mut() {
                let mut other = before.place();
                self.forget_for(&mut other, body)?;
                (left.locals, left.world) = (other.locals, other.world);
            }
        }
        if let Some(left) = round.returns.first() {
            let sort = match &left.value {
                Sv::T(t) => self.terms.bank.sort_of(*t)?,
                v => {
                    let t = self.term(&v.clone())?;
                    self.terms.bank.sort_of(t)?
                }
            };
            let returned = self.unknown(Bank::BOOL)?;
            let value = Sv::T(self.unknown(sort)?);
            let mut other = before.place();
            self.forget_for(&mut other, body)?;
            let when = self.terms.and(&[fl.live, returned])?;
            fl.returns.push(Left { when, value, locals: other.locals, world: other.world });
            let not = self.terms.not(returned)?;
            fl.live = self.terms.and(&[fl.live, not])?;
        }
        Ok(())
    }

    /// Everything the body of a loop may write has another value.
    fn forget_for(&mut self, fl: &mut Flow<'l>, body: &'l Block) -> R<()> {
        let mut states = BTreeSet::new();
        self.written_by(body, &mut states);
        self.forget(fl, &walk::assigned(body), &states)
    }

    /// These places have any value of their types.
    pub(super) fn forget(&mut self, fl: &mut Flow<'l>, locals: &BTreeSet<String>, states: &BTreeSet<StateId>) -> R<()> {
        for i in 0..fl.locals.len() {
            let local = fl.locals[i].clone();
            if !locals.contains(&*local.name) {
                continue;
            }
            fl.locals[i].value = match &local.value {
                Sv::Fun(_) | Sv::SomeFun => Sv::SomeFun,
                Sv::Dead => Sv::Dead,
                v => {
                    let t = self.term(v)?;
                    let sort = self.terms.bank.sort_of(t)?;
                    let new = self.unknown(sort)?;
                    if let Some(t) = local.check {
                        let is = self.conform(new, t)?;
                        self.fact(is, Since::Always);
                    }
                    Sv::T(new)
                }
            };
        }
        for &s in states {
            let state = self.lir.state(s);
            if fl.world.len() <= s.index() {
                continue;
            }
            let new = self.unknown_of(&state.ty)?;
            let is = self.conform(new, &state.check)?;
            self.fact(is, Since::Always);
            fl.world[s.index()] = new;
        }
        Ok(())
    }

    // ---- which states a piece may write

    fn written_by(&mut self, body: &'l Block, out: &mut BTreeSet<StateId>) {
        body.stmts.iter().for_each(|s| self.written_stmt(s, out));
    }

    fn written_stmt(&mut self, s: &'l Stmt, out: &mut BTreeSet<StateId>) {
        let mut rules = BTreeSet::new();
        let mut all = false;
        walk::stmts(std::slice::from_ref(s), &mut |s| written(s, out));
        walk::stmt_exprs(s, &mut |e| called(e, &mut rules, &mut all));
        self.of_rules(rules, all, out);
    }

    pub(super) fn written_in(&mut self, e: &'l Expr, out: &mut BTreeSet<StateId>) {
        let mut rules = BTreeSet::new();
        let mut all = false;
        walk::stmts(e, &mut |s| written(s, out));
        walk::exprs(e, &mut |e| called(e, &mut rules, &mut all));
        self.of_rules(rules, all, out);
    }

    fn of_rules(&mut self, rules: BTreeSet<RuleId>, all: bool, out: &mut BTreeSet<StateId>) {
        if all {
            out.extend((0..).map(StateId).take(self.lir.states.len()));
        }
        for r in rules {
            out.extend(self.written_by_rule(r));
        }
    }

    /// What a rule may write, itself and through what it calls.
    pub(super) fn written_by_rule(&mut self, r: RuleId) -> BTreeSet<StateId> {
        if let Some(known) = self.writes.get(&r) {
            return known.clone();
        }
        let lir = self.lir;
        let mut seen = BTreeSet::from([r]);
        let mut work = vec![r];
        let mut out = BTreeSet::new();
        let mut all = false;
        while let Some(r) = work.pop() {
            let Some(e) = lir.rule(r).body.expr() else { continue };
            let mut rules = BTreeSet::new();
            walk::stmts(e, &mut |s| written(s, &mut out));
            walk::exprs(e, &mut |e| called(e, &mut rules, &mut all));
            work.extend(rules.into_iter().filter(|r| seen.insert(*r)));
        }
        if all {
            out.extend((0..).map(StateId).take(lir.states.len()));
        }
        self.writes.insert(r, out.clone());
        out
    }
}

fn written(s: &Stmt, out: &mut BTreeSet<StateId>) {
    if let StmtKind::Assign { place, .. } | StmtKind::Mutate { place, .. } = &s.kind
        && let PlaceRoot::State(s) = &place.root
    {
        out.insert(*s);
    }
}

/// The rules an expression calls; `all` when it may write whatever there is.
fn called(e: &Expr, rules: &mut BTreeSet<RuleId>, all: &mut bool) {
    match &e.kind {
        ExprKind::CallRule { rule, .. } => _ = rules.insert(*rule),
        ExprKind::Emit { .. }
        | ExprKind::Start { .. }
        | ExprKind::Step { .. }
        | ExprKind::Await { .. }
        | ExprKind::Look { .. }
        | ExprKind::All { .. }
        | ExprKind::Race { .. }
        | ExprKind::Engine { .. } => *all = true,
        _ => {}
    }
}
