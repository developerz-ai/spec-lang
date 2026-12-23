//! Calls, unfolded: the prologue, the guards, the body and the check of the result, as the evaluator runs them. A call
//! that goes round, or one too many, is a name: what the function gives on these arguments in this world.

use super::{Callee, Encoder, Flow, Local, Meaning, R, Since, Sv, UNFOLD, lost};
use crate::claim::End;
use crate::term::Terms;
use spec_lang_ir::{FnId, RuleId, RuleKind};
use spec_lang_lir::{Body, Contract, DTy, Guard, Info, LTy, Param};
use spec_lang_proof::{Bank, TermId};
use spec_lang_syntax::Span;
use std::rc::Rc;

type Given<'l> = Vec<Option<Sv<'l>>>;

impl<'l> Encoder<'l> {
    /// Whether a call can be unfolded here.
    fn unfolds(&mut self, c: Callee) -> bool {
        self.unfolded += 1;
        self.unfolded <= UNFOLD && !self.calls.contains(&c)
    }

    pub(super) fn call_fn(&mut self, fl: &mut Flow<'l>, f: FnId, args: Given<'l>, span: Span) -> R<Sv<'l>> {
        let d = self.lir.func(f);
        let Some(params) = self.prologue(fl, Callee::Fn(f), args, span)? else { return Ok(Sv::Dead) };
        let own = std::mem::replace(&mut self.own, false);
        let (path, handled, unknowns) = (self.path.len(), self.handled, self.unknowns);
        let (log, calls, under) = (self.log.len(), self.calls.len(), self.under.len());
        let mut inner = fl.clone();
        let unfolded = if self.unfolds(Callee::Fn(f)) && !matches!(d.body, Body::Extern(_)) {
            self.calls.push(Callee::Fn(f));
            let mark = inner.fails.len();
            inner.locals.clone_from(&params);
            let v = self.body_of_fn(&mut inner, f);
            self.back_out(&mut inner, mark, fl.locals.clone());
            Some(v)
        } else {
            None
        };
        self.calls.truncate(calls);
        self.path.truncate(path);
        self.under.truncate(under);
        (self.own, self.handled) = (own, handled);
        match unfolded {
            Some(Ok(v)) if self.unknowns == unknowns => {
                *fl = inner;
                return Ok(v);
            }
            Some(Err(fault @ super::Gone::Fault(_))) => return Err(fault),
            Some(_) | None => {}
        }
        // What was learned of a body that is not kept is not kept either.
        self.log.truncate(log);
        self.unknowns = unknowns;
        self.named_call(fl, f, &params)
    }

    /// The call as a name. A function gives the same on the same arguments in the same world; a `foreign` one need not.
    fn named_call(&mut self, fl: &mut Flow<'l>, f: FnId, params: &[Local<'l>]) -> R<Sv<'l>> {
        self.hidden += 1;
        let d = self.lir.func(f);
        let sort = self.sorts.sort(&mut self.terms, &d.result)?;
        let mut key = Vec::with_capacity(params.len());
        for p in params {
            key.push(self.term(&p.value)?);
        }
        key.extend(&fl.world);
        let (value, fails, failure) = if matches!(d.body, Body::Extern(_)) {
            (self.unknown(sort)?, self.unknown(Bank::BOOL)?, self.unknown(self.sorts.failure)?)
        } else {
            (
                self.means(Meaning::Fn(f), &key, sort)?,
                self.means(Meaning::FnFails(f), &key, Bank::BOOL)?,
                self.means(Meaning::FnFailure(f), &key, self.sorts.failure)?,
            )
        };
        let fine = self.terms.not(fails)?;
        self.leave_unless(fl, fine, failure)?;
        // In a claim nothing is stated of a call that may stop: the claim would lean on it. Of what a foreign body gives
        // nobody has seen anything.
        if let (Some(t), None, false) = (&d.result_check, &self.asked, matches!(d.body, Body::Extern(_))) {
            let is = self.conform(value, t)?;
            let here = self.here(fl)?;
            let is = self.terms.implies(here, is)?;
            self.fact(is, Since::Here);
        }
        Ok(Sv::T(value))
    }

    /// The parameters as locals: absent ones by their defaults, which see those before them, then the check of each. The
    /// caller answers for all of them, at `span`; the evaluator says it where the parameters are declared. A default whose
    /// own calls come back to it ends where a run has the argument for it, and as terms never.
    fn prologue(
        &mut self,
        fl: &mut Flow<'l>,
        callee: Callee,
        args: Given<'l>,
        span: Span,
    ) -> R<Option<Vec<Local<'l>>>> {
        let (info, params): (&'l Info, &'l [Param]) = match callee {
            Callee::Fn(f) => (&self.lir.func(f).info, &self.lir.func(f).params),
            Callee::Rule(r) => (&self.lir.rule(r).info, &self.lir.rule(r).params),
        };
        let own = std::mem::replace(&mut self.own, false);
        let (around, mark) = (std::mem::take(&mut fl.locals), fl.fails.len());
        let mut values = Ok(());
        for (p, a) in params.iter().zip(args) {
            let value = match (a, &p.default) {
                (Some(v), _) => Ok(v),
                (None, Some(_)) if self.defaults.contains(&callee) => lost(span, "a default that leaves itself out"),
                (None, Some(d)) => {
                    self.defaults.push(callee);
                    let value = self.expr(fl, d);
                    self.defaults.pop();
                    value
                }
                (None, None) => lost(info.span, "an argument that is missing"),
            };
            match value {
                Ok(value) => {
                    fl.locals.push(Local { name: Rc::from(p.name.as_str()), value, check: Some(&p.check) });
                }
                Err(gone) => {
                    values = Err(gone);
                    break;
                }
            }
        }
        self.own = own;
        let locals = std::mem::take(&mut fl.locals);
        self.back_out(fl, mark, around);
        values?;
        if fl.live == Terms::FALSE {
            return Ok(None);
        }
        for (p, l) in params.iter().zip(&locals) {
            if !self.says_nothing(&p.check) {
                let v = self.term(&l.value)?;
                let end = End::Stop { code: "E-CLAIM", span: info.span, says: format!("argument `{}`: ", p.name) };
                self.owed(fl, v, &p.check, span, end, &format!("arg:{}.{}", info.name, p.name))?;
            }
        }
        Ok(Some(locals))
    }

    /// What runs of a function behind its prologue.
    pub(super) fn body_of_fn(&mut self, fl: &mut Flow<'l>, f: FnId) -> R<Sv<'l>> {
        let d = self.lir.func(f);
        self.guards(fl, &d.guards)?;
        self.contracts(&d.pre, &d.post)?;
        self.run(fl, &d.info, &d.body, d.result_check.as_ref())
    }

    pub(super) fn body_of_rule(&mut self, fl: &mut Flow<'l>, r: RuleId) -> R<Sv<'l>> {
        let d = self.lir.rule(r);
        let before = fl.world.clone();
        let mark = fl.fails.len();
        if let Some(replay) = &d.replay {
            return lost(replay.key.span, "`@idempotent`");
        }
        self.guards(fl, &d.guards)?;
        self.contracts(&d.pre, &d.post)?;
        let v = self.run(fl, &d.info, &d.body, d.result_check.as_ref())?;
        // All or nothing.
        for left in &mut fl.fails[mark..] {
            left.world.clone_from(&before);
        }
        Ok(v)
    }

    /// The body, and the check of what it gives.
    fn run(&mut self, fl: &mut Flow<'l>, info: &Info, body: &'l Body, result: Option<&'l DTy>) -> R<Sv<'l>> {
        let v = match body {
            Body::Expr(e) => self.expr(fl, e)?,
            Body::Extern(x) => return lost(info.span, format!("a foreign body, `{}`", x.symbol)),
            Body::Machine(_) => return lost(info.span, "a `machine` body"),
            Body::Template => return lost(info.span, "a generic declaration"),
        };
        if let (Some(t), true) = (result, fl.live != Terms::FALSE)
            && !self.says_nothing(t)
        {
            let v = self.term(&v)?;
            let end = End::Stop { code: "E-CLAIM", span: info.span, says: "the result: ".into() };
            self.owed(fl, v, t, info.span, end, "result")?;
        }
        Ok(v)
    }

    fn guards(&mut self, fl: &mut Flow<'l>, guards: &'l [Guard]) -> R<()> {
        for g in guards {
            if fl.live == Terms::FALSE {
                return Ok(());
            }
            // A condition that fails is one that does not hold.
            let mut inner = self.enter(fl, Terms::TRUE)?;
            self.handled += 1;
            let holds = self.value(&mut inner, &g.cond)?;
            self.handled -= 1;
            let caught: Vec<TermId> = inner.fails.drain(..).map(|l| l.when).collect();
            self.exit(fl, &mut inner)?;
            let failed = self.terms.or(&caught)?;
            let fine = self.terms.not(failed)?;
            let holds = match holds {
                Some(h) => self.terms.and(&[fine, h])?,
                None => Terms::FALSE,
            };
            let not = self.terms.not(holds)?;
            // Its data is worked out only then.
            let mut other = self.enter(fl, not)?;
            let data = self.values(&mut other, &g.error.args)?;
            if let Some(data) = data {
                let types: Vec<LTy> = g.error.args.iter().map(|a| a.ty.clone()).collect();
                let failure = self.sorts.failure(&mut self.terms, &g.error.name, &types, &data)?;
                self.leave_unless(&mut other, Terms::FALSE, failure)?;
            }
            self.exit(fl, &mut other)?;
            fl.live = self.terms.and(&[fl.live, holds])?;
        }
        Ok(())
    }

    fn contracts(&mut self, pre: &'l [Contract], post: &'l [Contract]) -> R<()> {
        match pre.iter().chain(post).next() {
            Some(c) => lost(c.span, "`@pre` and `@post`"),
            None => Ok(()),
        }
    }

    pub(super) fn call_rule(&mut self, fl: &mut Flow<'l>, r: RuleId, args: Given<'l>, span: Span) -> R<Sv<'l>> {
        let d = self.lir.rule(r);
        if d.kind == RuleKind::Task {
            return lost(span, "a call of a task");
        }
        let Some(params) = self.prologue(fl, Callee::Rule(r), args, span)? else { return Ok(Sv::Dead) };
        if self.unfolds(Callee::Rule(r)) {
            let (own, locals) = (std::mem::replace(&mut self.own, false), fl.locals.clone());
            let (path, handled, calls, under) = (self.path.len(), self.handled, self.calls.len(), self.under.len());
            self.calls.push(Callee::Rule(r));
            let mut inner = fl.clone();
            let mark = inner.fails.len();
            inner.locals = params;
            let v = self.body_of_rule(&mut inner, r);
            self.back_out(&mut inner, mark, locals);
            self.calls.truncate(calls);
            self.path.truncate(path);
            self.under.truncate(under);
            (self.own, self.handled) = (own, handled);
            match v {
                Err(super::Gone::Lost { .. }) => {}
                v => {
                    let v = v?;
                    *fl = inner;
                    return Ok(v);
                }
            }
        }
        // What it may write has any value of its type; where it fails, nothing has changed.
        self.hidden += 1;
        let (fine, failure) = (self.unknown(Bank::BOOL)?, self.unknown(self.sorts.failure)?);
        self.leave_unless(fl, fine, failure)?;
        let states = self.written_by_rule(r);
        self.forget(fl, &std::collections::BTreeSet::new(), &states)?;
        let value = self.unknown_of(&d.result)?;
        if let Some(t) = &d.result_check {
            let is = self.conform(value, t)?;
            self.fact(is, Since::Always);
        }
        Ok(Sv::T(value))
    }
}
