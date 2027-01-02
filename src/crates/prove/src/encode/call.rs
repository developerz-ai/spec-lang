//! Calls, unfolded: the prologue, the guards, the body and the check of the result, as the evaluator runs them. A call
//! that goes round, or one too many, is a name: what the function gives on these arguments in this world.
//!
//! **Contracts.** `@pre` is owed by whoever calls, and known in the body. `@post` is owed by the body, and known behind
//! every call, also of one that is a name: so what a function promises is shown of its body with the promise known of the
//! calls that come back to it. A run that ends has finitely many of them, and the innermost leans on none.
//!
//! **A rule with `@idempotent`** is two in the LIR: one that keeps the replies, and one that it calls the first time
//! (`Rule.first_of`), with the guards, the contract and the body. Here they are one again: what the second claims is
//! claimed by the rule in the text, and its `@pre` is owed by whoever called that.

use super::writes::Written;
use super::{Callee, Encoder, Entry, Flow, Local, Meaning, NotSeen, R, Since, Sv, To, UNFOLD, lost};
use crate::claim::{End, Kind, Owed};
use crate::term::Terms;
use crate::words;
use spec_lang_ir::{FnId, RuleId, RuleKind, StateId};
use spec_lang_lir::facts;
use spec_lang_lir::node::Expr;
use spec_lang_lir::{Body, Contract, DTy, Guard, Info, LTy, Param};
use spec_lang_proof::{Bank, TermId};
use spec_lang_syntax::Span;
use std::rc::Rc;

type Given<'l> = Vec<Option<Sv<'l>>>;

/// Who calls: where, and whether that is the declaration that is looked at.
#[derive(Clone, Copy, Debug)]
pub(super) struct By {
    span: Span,
    own: bool,
}

impl<'l> Encoder<'l> {
    /// Whether a call can be unfolded here.
    fn unfolds(&mut self, c: Callee) -> bool {
        self.unfolded += 1;
        self.unfolded <= UNFOLD && !self.calls.contains(&c)
    }

    pub(super) fn call_fn(&mut self, fl: &mut Flow<'l>, f: FnId, args: Given<'l>, span: Span) -> R<Sv<'l>> {
        let d = self.lir.func(f);
        let callee = Callee::Fn(f);
        let Some(params) = self.prologue(fl, callee, args, span)? else { return Ok(Sv::Dead) };
        let by = By { span, own: std::mem::replace(&mut self.own, false) };
        let mut entry = Flow { locals: params.clone(), ..fl.place() };
        let has_contract = !d.pre.is_empty() || !d.post.is_empty();
        let says = self.may_ask(callee, by, (&d.info, has_contract));
        // A contract nobody looks at runs all the same, and calls the functions it was given.
        let unseen = has_contract && !says && self.is_given_functions(f);
        if says {
            self.before_fn(&mut entry, f, Some(by))?;
        } else {
            self.guards(&mut entry, &d.guards)?;
        }
        if unseen {
            self.forget_all_that_functions_write(&mut entry)?;
        }
        let (path, handled, unknowns) = (self.path.len(), self.handled, self.unknowns);
        let (log, calls, under) = (self.log.len(), self.calls.len(), self.under.len());
        let (holes, ways) = (self.holes.len(), self.ways.len());
        let unfolded = if self.unfolds(callee) && !matches!(d.body, Body::Extern(_)) {
            self.calls.push(callee);
            let mut inner = entry.place();
            Some(self.run(&mut inner, &d.info, &d.body, d.result_check.as_ref()).map(|v| (inner, v)))
        } else {
            None
        };
        self.calls.truncate(calls);
        self.path.truncate(path);
        self.under.truncate(under);
        self.handled = handled;
        let is_unfolded = unfolded.is_some();
        let v = match unfolded {
            Some(Ok((inner, v))) if self.unknowns == unknowns => {
                entry.go_on(inner);
                v
            }
            Some(Err(fault @ super::Gone::Fault(_))) => return Err(fault),
            Some(_) | None => {
                // What was learned of a body that is not kept is not kept either.
                self.log.truncate(log);
                self.holes.truncate(holes);
                self.ways.truncate(ways);
                self.entered.clear();
                self.unknowns = unknowns;
                let (of, facts) = (facts::Callee::Fn(f), self.facts);
                self.hide(Some(span), || {
                    let so = if facts.is_recursive(of) {
                        "which calls itself"
                    } else if facts.callee(of).blocks {
                        "which comes to a `?hole` or a `foreign` body"
                    } else if is_unfolded {
                        "which has a loop, or another piece whose value nobody knows"
                    } else {
                        "behind so many calls"
                    };
                    format!("`{}`, {so}", words::short_name(self.lir, &d.info))
                });
                self.named_call(&mut entry, f, &params)?
            }
        };
        if says {
            self.promised(&mut entry, callee, &d.info, &d.post, &v)?;
        }
        if let (Some(s), None) = (d.view_of, &self.asked) {
            let seen = self.term(&v)?;
            self.some_rows_of(seen, entry.world[s.index()], &self.lir.state(s).check)?;
        }
        if unseen {
            self.forget_all_that_functions_write(&mut entry)?;
        }
        self.own = by.own;
        self.back_out(&mut entry, 0, fl.locals.clone());
        fl.go_on(entry);
        Ok(v)
    }

    fn is_given_functions(&self, f: FnId) -> bool {
        self.lir.func(f).params.iter().any(|p| self.lir.holds_function(&p.ty))
    }

    fn forget_all_that_functions_write(&mut self, fl: &mut Flow<'l>) -> R<()> {
        let written = self.written_by_any_function();
        self.forget(fl, &written)
    }

    /// The call as a name. A function gives the same on the same arguments in the same world, but for one that asks
    /// something outside of it.
    fn named_call(&mut self, fl: &mut Flow<'l>, f: FnId, params: &[Local<'l>]) -> R<Sv<'l>> {
        let d = self.lir.func(f);
        let sort = self.sorts.sort(&mut self.terms, &d.result)?;
        let mut key = Vec::with_capacity(params.len());
        for p in params {
            key.push(self.term(&p.value)?);
        }
        key.extend(&fl.world);
        let (value, fails, failure) = if self.gives_the_same(f) {
            (
                self.means(Meaning::Fn(f), &key, sort)?,
                self.means(Meaning::FnFails(f), &key, Bank::BOOL)?,
                self.means(Meaning::FnFailure(f), &key, self.sorts.failure)?,
            )
        } else {
            (self.unknown(sort)?, self.unknown(Bank::BOOL)?, self.unknown(self.sorts.failure)?)
        };
        let fine = self.terms.not(fails)?;
        // It writes what a function that it is given writes.
        if self.is_given_functions(f) {
            self.forget_all_that_functions_write(fl)?;
        }
        self.leave_unless(fl, fine, failure, self.facts.fns[f.index()].can_fail())?;
        // In a claim nothing is stated of a call that may stop: the claim would lean on it. Of what a foreign body gives
        // nobody has seen anything.
        if let (Some(t), None, false) = (&d.result_check, &self.asked, matches!(d.body, Body::Extern(_))) {
            self.gave(fl, value, t, d.info.span)?;
        }
        Ok(Sv::T(value))
    }

    /// The parameters as locals: absent ones by their defaults, which see those before them, then the check of each. The
    /// caller answers for all of them, at `span`; the evaluator says it where the parameters are declared. It answers for
    /// what a default claims on its way, too: who looks at the callee has every argument, and never comes there. A default
    /// whose own calls come back to it ends where a run has the argument for it, and as terms never.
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
                let called = self.in_text(callee).unwrap_or(&info.name);
                self.owed(fl, v, &p.check, span, end, &format!("arg:{called}.{}", p.name))?;
            }
        }
        Ok(Some(locals))
    }

    /// What runs of a function behind its prologue, for the declaration that is looked at.
    pub(super) fn body_of_fn(&mut self, fl: &mut Flow<'l>, f: FnId) -> R<Sv<'l>> {
        let d = self.lir.func(f);
        self.before_fn(fl, f, None)?;
        let v = self.run(fl, &d.info, &d.body, d.result_check.as_ref())?;
        self.promised(fl, Callee::Fn(f), &d.info, &d.post, &v)?;
        Ok(v)
    }

    /// The same of a rule.
    pub(super) fn body_of_rule(&mut self, fl: &mut Flow<'l>, r: RuleId) -> R<Sv<'l>> {
        let d = self.lir.rule(r);
        let (before, mark) = (fl.world.clone(), fl.fails.len());
        self.before_rule(fl, r, None)?;
        let v = self.run(fl, &d.info, &d.body, d.result_check.as_ref())?;
        self.promised(fl, Callee::Rule(r), &d.info, &d.post, &v)?;
        all_or_nothing(fl, mark, &before);
        Ok(v)
    }

    /// What runs of a function between its prologue and its body. `by` calls it; `None`: nobody here.
    fn before_fn(&mut self, fl: &mut Flow<'l>, f: FnId, by: Option<By>) -> R<()> {
        let d = self.lir.func(f);
        self.guards(fl, &d.guards)?;
        self.owes(fl, Callee::Fn(f), (&d.info, &d.pre), by)?;
        self.olds(fl, Callee::Fn(f), &d.olds)
    }

    fn before_rule(&mut self, fl: &mut Flow<'l>, r: RuleId, by: Option<By>) -> R<()> {
        let d = self.lir.rule(r);
        if let Some(replay) = &d.replay {
            return lost(replay.key.span, "`@idempotent`");
        }
        let (first, then) = d.around_pre();
        self.guards(fl, first)?;
        self.owes(fl, Callee::Rule(r), (&d.info, &d.pre), by)?;
        self.guards(fl, then)?;
        self.olds(fl, Callee::Rule(r), &d.olds)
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
            self.owed(fl, v, t, info.span, End::of_result(info.span), "result")?;
        }
        Ok(v)
    }

    fn guards(&mut self, fl: &mut Flow<'l>, guards: &'l [Guard]) -> R<()> {
        for g in guards {
            if fl.live == Terms::FALSE {
                return Ok(());
            }
            let holds = self.holds(fl, &g.cond)?;
            let not = self.terms.not(holds)?;
            let around = self.now.replace(g.cond.span);
            // Its data is worked out only then.
            if not != Terms::FALSE && holds != Terms::FALSE {
                self.goes_on(fl, holds)?;
                if let Some(way) = self.ways.last_mut() {
                    (way.asks, way.needs) = (true, Some(g.cond.span));
                }
            }
            let mut other = self.enter(fl, not)?;
            let data = self.values(&mut other, &g.error.args)?;
            self.now = around;
            for way in self.entered.drain(..) {
                self.ways[way].to = To::Failure;
            }
            if let Some(data) = data {
                let types: Vec<LTy> = g.error.args.iter().map(|a| a.ty.clone()).collect();
                let failure = self.sorts.failure(&mut self.terms, &g.error.name, &types, &data)?;
                self.leave_unless(&mut other, Terms::FALSE, failure, true)?;
            }
            self.exit(fl, &mut other)?;
            fl.live = self.terms.and(&[fl.live, holds])?;
        }
        Ok(())
    }

    /// Whether a condition holds: one that fails does not.
    pub(super) fn holds(&mut self, fl: &mut Flow<'l>, cond: &'l Expr) -> R {
        let (fine, value) = self.caught(fl, |s, inner| s.value(inner, cond))?;
        match value {
            Some(holds) => Ok(self.terms.and(&[fine, holds])?),
            None => Ok(Terms::FALSE),
        }
    }

    /// `f` where a failure goes no further, and when it does not fail.
    fn caught<T>(&mut self, fl: &mut Flow<'l>, f: impl FnOnce(&mut Self, &mut Flow<'l>) -> R<T>) -> R<(TermId, T)> {
        let mut inner = self.enter(fl, Terms::TRUE)?;
        self.handled += 1;
        let value = f(self, &mut inner)?;
        self.handled -= 1;
        let ways = std::mem::take(&mut inner.fails);
        self.exit(fl, &mut inner)?;
        // Who asks writes nothing, but for a function that was given to it.
        let ends: Vec<&[TermId]> = ways.iter().map(|l| &*l.world).chain([&*inner.world]).collect();
        let changed = |s: &StateId| ends.iter().any(|w| w.get(s.index()) != fl.world.get(s.index()));
        let states = (0..).map(StateId).take(fl.world.len()).filter(changed).collect();
        self.forget(fl, &Written { states, ..Written::default() })?;
        let caught: Vec<TermId> = ways.iter().map(|l| l.when).collect();
        let failed = self.terms.or(&caught)?;
        Ok((self.terms.not(failed)?, value))
    }

    // ---- contracts

    /// Whether the contract of a callee is looked at. Not one that comes back to itself, nor behind too many calls: no
    /// claim of it is asked for then, and that is said.
    fn may_ask(&mut self, callee: Callee, by: By, (info, has_one): (&Info, bool)) -> bool {
        let again = self.asking.contains(&callee);
        let may = !again && self.unfolded <= UNFOLD;
        if has_one && !may {
            let behind = if again { "in what it promises" } else { "behind so many calls" };
            let what = format!("what `{}` promises, {behind}", info.name);
            self.hide(Some(by.span), || what.clone());
            if by.own && self.asked.is_none() {
                self.not_seen.push(NotSeen { span: Some(by.span), what });
            }
        }
        may
    }

    /// `@pre`: known where the declaration is looked at, for a run that breaks it does not get here; owed by a caller.
    fn owes(
        &mut self,
        fl: &mut Flow<'l>,
        callee: Callee,
        (info, pre): (&'l Info, &'l [Contract]),
        by: Option<By>,
    ) -> R<()> {
        for c in pre {
            if fl.live == Terms::FALSE {
                return Ok(());
            }
            let holds = self.of_contract(callee, |s| s.holds(fl, &c.cond))?;
            let end = End::Stop { code: "E-CLAIM-PRE", span: c.span, says: format!("a `@pre` of `{}`", info.name) };
            let called = self.in_text(callee).unwrap_or(&info.name);
            if let Some(by) = by {
                let own = std::mem::replace(&mut self.own, by.own);
                self.claim(fl, holds, Kind::Pre, by.span, end, &format!("pre:{called}"))?;
                self.own = own;
            } else {
                let path = self.here(fl)?;
                let term = self.terms.implies(path, holds)?;
                let (each, owed) = (self.under.clone(), Some(Owed { at: None, end }));
                self.log.push(Entry::Fact { term, path: vec![path], since: Since::Here, each, owed, at: self.now });
            }
        }
        Ok(())
    }

    pub(super) fn name_of(&self, callee: Callee) -> &'l String {
        match callee {
            Callee::Fn(f) => &self.lir.func(f).info.qualified,
            Callee::Rule(r) => &self.lir.rule(r).info.qualified,
        }
    }

    /// The name that a caller knows, where `callee` is a part of a rule, or a `fn` over some of the rows.
    fn in_text(&self, callee: Callee) -> Option<&'l str> {
        let info = match callee {
            Callee::Rule(r) => &self.lir.rule(self.lir.rule(r).first_of?).info,
            Callee::Fn(f) => &self.lir.func(self.lir.func(f).copy_of.as_ref()?.func).info,
        };
        Some(&info.name)
    }

    /// Each `old(..)` as a local. One that fails before the body breaks the promise it is in.
    fn olds(&mut self, fl: &mut Flow<'l>, callee: Callee, olds: &'l [(String, Expr)]) -> R<()> {
        for (name, before) in olds {
            if fl.live == Terms::FALSE {
                return Ok(());
            }
            let mut goes_on = Terms::TRUE;
            let (fine, value) = self.of_contract(callee, |s| {
                s.caught(fl, |s, inner| {
                    let v = s.expr(inner, before);
                    goes_on = inner.live;
                    v
                })
            })?;
            let end = End::Stop { code: "E-CLAIM-POST", span: before.span, says: "`old(..)` fails".into() };
            self.claim(fl, fine, Kind::Post, before.span, end, "old")?;
            fl.live = self.terms.and(&[fl.live, goes_on])?;
            fl.locals.push(Local { name: Rc::from(name.as_str()), value, check: None });
        }
        Ok(())
    }

    /// `@post`, of what the body gave: owed by the declaration that is looked at, known of one that it calls.
    fn promised(
        &mut self,
        fl: &mut Flow<'l>,
        callee: Callee,
        info: &Info,
        post: &'l [Contract],
        gave: &Sv<'l>,
    ) -> R<()> {
        let mark = fl.locals.len();
        fl.locals.push(Local { name: Rc::from("result"), value: gave.clone(), check: None });
        for c in post {
            if fl.live == Terms::FALSE {
                break;
            }
            let holds = self.of_contract(callee, |s| s.holds(fl, &c.cond))?;
            let end = End::Stop { code: "E-CLAIM-POST", span: c.span, says: format!("a `@post` of `{}`", info.name) };
            self.claim(fl, holds, Kind::Post, c.span, end, "post")?;
        }
        fl.locals.truncate(mark);
        Ok(())
    }

    /// Works out a condition of the contract of `callee`, which may call it again.
    fn of_contract<T>(&mut self, callee: Callee, f: impl FnOnce(&mut Self) -> R<T>) -> R<T> {
        self.asking.push(callee);
        let r = f(self);
        self.asking.pop();
        r
    }

    pub(super) fn call_rule(&mut self, fl: &mut Flow<'l>, r: RuleId, args: Given<'l>, span: Span) -> R<Sv<'l>> {
        let d = self.lir.rule(r);
        if d.kind == RuleKind::Task {
            return lost(span, "a call of a task");
        }
        let callee = Callee::Rule(r);
        let outer = self.own;
        // One that is made for somebody (`Rule.on_behalf`) is made by whoever called what makes it.
        let (span, own) = match (self.calls.last(), self.caller) {
            (Some(Callee::Rule(by)), Some(caller)) if self.lir.rule(*by).on_behalf == Some(r) => {
                (caller.span, caller.own)
            }
            _ => (span, outer),
        };
        // The arguments are those that the rule in the text was called with, and were looked at there.
        self.own = own && d.first_of.is_none();
        let params = self.prologue(fl, callee, args, span);
        self.own = outer;
        let Some(params) = params? else { return Ok(Sv::Dead) };
        let by = By { span, own };
        self.own = own && d.first_of.is_some();
        let owes = if d.first_of.is_some() { self.caller } else { Some(by) };
        let around = self.caller.replace(by);
        let mut entry = Flow { locals: params, ..fl.place() };
        let says = d.replay.is_none() && self.may_ask(callee, by, (&d.info, !d.pre.is_empty() || !d.post.is_empty()));
        if d.replay.is_none() {
            self.before_rule(&mut entry, r, owes.filter(|_| says))?;
        }
        let mut unfolded = None;
        // Nobody rules on it alone: the second part of a rule, or the call of one for somebody.
        let is_a_part = d.first_of.is_some() || d.on_behalf.is_some();
        if d.replay.is_none() && self.unfolds(callee) {
            let (path, handled, calls, under) = (self.path.len(), self.handled, self.calls.len(), self.under.len());
            self.calls.push(callee);
            let mut inner = entry.place();
            let v = self.run(&mut inner, &d.info, &d.body, d.result_check.as_ref());
            self.own = own && is_a_part;
            self.calls.truncate(calls);
            self.path.truncate(path);
            self.under.truncate(under);
            self.handled = handled;
            unfolded = match v {
                Ok(v) => Some((inner, v)),
                Err(super::Gone::Lost { span: at, what }) => {
                    // Listed here for what nobody looks at alone; for any other where the callee itself is looked at.
                    self.not_seen(at.or(Some(span)), what);
                    None
                }
                Err(fault) => return Err(fault),
            };
        } else if is_a_part {
            self.own = own;
            self.not_seen(
                Some(span),
                format!("`{}`, behind so many calls", self.lir.rule(d.on_behalf.unwrap_or(r)).info.name),
            );
        }
        self.caller = around;
        let v = match unfolded {
            Some((inner, v)) => {
                entry.go_on(inner);
                v
            }
            None => {
                // What it may write has any value of its type; where it fails, nothing has changed.
                self.hide(Some(span), || format!("a call of `{}`", words::short_name(self.lir, &d.info)));
                let (fine, failure) = (self.unknown(Bank::BOOL)?, self.unknown(self.sorts.failure)?);
                self.leave_unless(&mut entry, fine, failure, self.facts.rules[r.index()].can_fail())?;
                let (written, mark) = (self.written_by_rule(r), self.log.len());
                self.forget(&mut entry, &written)?;
                for entry in &mut self.log[mark..] {
                    if let Entry::Fact { owed, .. } = entry {
                        *owed = Some(Owed { at: Some(d.info.span), end: End::Body });
                    }
                }
                let value = self.unknown_of(&d.result)?;
                if let Some(t) = &d.result_check {
                    self.gave(&entry, value, t, d.info.span)?;
                }
                Sv::T(value)
            }
        };
        if says {
            self.promised(&mut entry, callee, &d.info, &d.post, &v)?;
        }
        self.own = outer;
        self.back_out(&mut entry, 0, fl.locals.clone());
        all_or_nothing(&mut entry, 0, &fl.world);
        fl.go_on(entry);
        Ok(v)
    }
}

/// A rule that fails leaves the world as it was.
fn all_or_nothing(fl: &mut Flow<'_>, mark: usize, before: &[TermId]) {
    for left in &mut fl.fails[mark..] {
        left.world = before.to_vec();
    }
}
