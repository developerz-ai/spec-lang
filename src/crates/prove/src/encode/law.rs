//! A step of a trace, and what a law says of it, as terms.
//!
//! A step is one call of a rule that ended, by a value or a refusal, from any world of the declared types. Whether a
//! rule keeps a law is asked of such a step, and so of every step there is. A run that a broken promise stops makes no
//! step, so what a step passed is known of it: the promises themselves are claims of the rule, and `law/ends.rs` asks
//! whether they are kept.
//!
//! A law that fails or is stopped does not hold. It does not rule a start out either: only a law that says no does that.

use super::{Encoder, Entry, Flow, Gone, Inputs, Local, Outcome, R, Since, Sv, locals, lost};
use crate::term::Terms;
use spec_lang_ir::{ERR_TAG, LawId, OK_TAG, RuleId, StateId};
use spec_lang_lir::eval::value::Value;
use spec_lang_lir::node::{Expr, ExprKind, Logic};
use spec_lang_lir::{LTy, Law, Prim, StateRole};
use spec_lang_proof::{Fault, TermId};
use std::rc::Rc;

/// What is not known of a law with a piece that may be stopped and is not followed: `Encoder::first_hidden`.
pub(crate) const HIDES: &str = "a law that calls what may be stopped, and does not show it";

/// A call as a trace shows it.
#[derive(Debug)]
pub(crate) struct Event {
    pub rule: RuleId,
    pub args: Vec<TermId>,
}

/// A step as a law sees it.
#[derive(Debug)]
pub(crate) struct Seen {
    pub event: Rc<Event>,
    pub reply: (TermId, LTy),
    pub before: Rc<[TermId]>,
    pub after: Rc<[TermId]>,
}

/// One call of a rule that ended, from any world and with any arguments of the declared types.
#[derive(Clone, Debug)]
pub struct Step {
    pub inputs: Inputs,
    pub outcome: Outcome,
    /// The ways it ended: by a value, and with each error, as a person calls them.
    pub ways: Vec<(String, TermId)>,
    seen: Rc<Seen>,
}

impl Step {
    pub fn before(&self) -> Rc<[TermId]> {
        self.seen.before.clone()
    }

    pub fn after(&self) -> Rc<[TermId]> {
        self.seen.after.clone()
    }
}

/// Which of a trace a part of a law is asked of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Each {
    States,
    Steps,
}

/// Where a law is asked.
#[derive(Clone, Debug)]
pub enum Place {
    World(Rc<[TermId]>),
    Step(Box<Step>),
    /// Of a law over values.
    Nowhere,
}

/// What a law says at one place, of `others`, the values of its other parameters.
#[derive(Clone, Debug)]
pub struct Said {
    pub others: Vec<TermId>,
    /// These are of their types.
    pub typed: TermId,
    /// It gives a value: nothing in it fails or is stopped.
    pub answers: TermId,
    /// It gives true.
    pub holds: TermId,
}

/// What a law asks of each state and of each step, when that is all it asks and none of it speaks of the trace: a
/// function each. `None` for any other law of a trace.
pub fn parts(law: &Law) -> Option<Vec<(Each, &Expr)>> {
    let trace = &law.params[law.trace?].name;
    if law.beside.is_some() || !law.whole_decides {
        return None;
    }
    let mut out = Vec::new();
    let mut work = vec![&law.body];
    while let Some(e) = work.pop() {
        match &e.kind {
            ExprKind::Logic { op: Logic::And, left, right } => work.extend([&**right, &**left]),
            ExprKind::Prim { op: Prim::ListAll, args, .. } => {
                let [list, asks] = &args[..] else { return None };
                let ExprKind::Prim { op, args: of, .. } = &list.kind else { return None };
                let each = match op {
                    Prim::TraceStates => Each::States,
                    Prim::TraceSteps => Each::Steps,
                    _ => return None,
                };
                if !matches!(&of[..], [Expr { kind: ExprKind::Local(name), .. }] if name == trace) {
                    return None;
                }
                out.push((each, asks));
            }
            _ => return None,
        }
    }
    Some(out)
}

impl<'l> Encoder<'l> {
    /// A call of the rule, ended.
    pub fn step(&mut self, r: RuleId) -> R<Step> {
        let d = self.lir.rule(r);
        let (mut fl, inputs) = self.start(Some(d.info.span), &d.params, None)?;
        fl.locals = locals(&d.params, &inputs.args);
        // What it claims is claimed where the rule itself is looked at. Here it is known.
        self.own = false;
        self.calls.push(super::Callee::Rule(r));
        let value = self.body_of_rule(&mut fl, r)?;
        self.calls.pop();
        let mut ways = vec![("it gives a value".to_string(), fl.live)];
        for left in &fl.fails {
            let name = self.error_of(&left.value).map_or("it fails".to_string(), |n| format!("it is refused with {n}"));
            match ways.iter_mut().find(|(n, _)| *n == name) {
                Some((_, when)) => *when = self.terms.or(&[*when, left.when])?,
                None => ways.push((name, left.when)),
            }
        }
        let ended: Vec<TermId> = ways.iter().map(|(_, when)| *when).collect();
        let ended = self.terms.or(&ended)?;
        self.fact(ended, Since::Here);
        let outcome = self.outcome(fl, value)?;
        let ty = LTy::Outcome(Box::new(d.result.clone()));
        let reply = self.reply(&outcome, &ty)?;
        let mut after = Vec::with_capacity(outcome.world.len());
        for (&now, &was) in outcome.world.iter().zip(&inputs.world) {
            after.push(self.terms.ite(outcome.gives, now, was)?);
        }
        let event = Rc::new(Event { rule: r, args: inputs.args.clone() });
        let seen = Seen { event, reply: (reply, ty), before: inputs.world.clone().into(), after: after.into() };
        Ok(Step { inputs, outcome, ways, seen: Rc::new(seen) })
    }

    fn error_of(&self, failure: &Sv<'l>) -> Option<String> {
        let Sv::T(t) = failure else { return None };
        let spec_lang_proof::Op::Con(con) = self.terms.op(*t).ok()?.op else { return None };
        self.sorts.failure_of(con).map(|(name, _)| name.to_string())
    }

    fn reply(&mut self, o: &Outcome, ty: &LTy) -> R {
        let ok = match o.value {
            Some(v) => {
                let con = self.sorts.con(&mut self.terms, ty, OK_TAG)?;
                Some(self.terms.con(con, &[v])?)
            }
            // Nothing gives a value, or what is given is a function.
            None if o.gives == Terms::FALSE => None,
            None => return Err(Gone::Lost { span: None, what: "a rule that gives a function".into() }),
        };
        let err = match o.failure {
            Some(f) => {
                let con = self.sorts.con(&mut self.terms, ty, ERR_TAG)?;
                Some(self.terms.con(con, &[f])?)
            }
            None => None,
        };
        match (ok, err) {
            (Some(ok), Some(err)) => Ok(self.terms.ite(o.gives, ok, err)?),
            (Some(one), None) | (None, Some(one)) => Ok(one),
            (None, None) => Err(Gone::Lost { span: None, what: "a rule that never ends".into() }),
        }
    }

    /// These values as a world.
    pub fn world_of(&mut self, values: &[Value<'l>]) -> R<Rc<[TermId]>> {
        let mut out = Vec::with_capacity(values.len());
        for (s, v) in self.lir.states.iter().zip(values) {
            out.push(self.of_value(v, &s.ty, s.info.span)?);
        }
        Ok(out.into())
    }

    /// A world of the declared types, any one.
    pub fn any_world(&mut self) -> R<Rc<[TermId]>> {
        let (_, inputs) = self.start(None, &[], None)?;
        Ok(inputs.world.into())
    }

    /// What the law says at a place, of any one value of each other parameter. With `every` what is learned on the way is
    /// said of all of them, else these are of their types.
    pub fn said(&mut self, l: LawId, at: &Place, every: bool) -> R<Said> {
        let law = self.lir.law(l);
        let (from, newest) = (self.log.len(), self.under.len());
        let mut others = Vec::new();
        for p in law.others() {
            others.push(self.input(&p.ty)?);
        }
        if every {
            self.under.extend(&others);
        }
        let said = self.said_of(law, at, others.clone());
        self.under.truncate(newest);
        let said = said?;
        if every {
            self.of_all(from, &others)?;
        } else {
            self.fact(said.typed, Since::Always);
        }
        Ok(said)
    }

    fn said_of(&mut self, law: &'l Law, at: &Place, others: Vec<TermId>) -> R<Said> {
        let mut typed = Vec::new();
        for (p, &v) in law.others().zip(&others) {
            typed.push(self.conform(v, &p.check)?);
        }
        let (mut answers, mut holds) = (Vec::new(), Vec::new());
        let mut ask = |s: &mut Self, f: &'l Expr, of: Option<Sv<'l>>| -> R<()> {
            let (there, true_there) = s.answer_of(law, &others, f, of)?;
            answers.push(there);
            holds.push(true_there);
            Ok(())
        };
        if law.trace.is_none() {
            ask(self, &law.body, None)?;
        }
        for (each, f) in parts(law).into_iter().flatten() {
            match (each, at) {
                (Each::States, Place::World(w)) => ask(self, f, Some(Sv::World(w.clone())))?,
                (Each::Steps, Place::Step(s)) => ask(self, f, Some(Sv::Step(s.seen.clone())))?,
                (Each::States, Place::Step(_) | Place::Nowhere) | (Each::Steps, Place::World(_) | Place::Nowhere) => {}
            }
        }
        let [typed, answers, holds] = [typed, answers, holds].map(|all| self.terms.and(&all));
        Ok(Said { others, typed: typed?, answers: answers?, holds: holds? })
    }

    /// Whether `f`, a function of `of` or a value alone, gives a value, so that nothing on the way fails or is stopped;
    /// and whether it gives true.
    fn answer_of(&mut self, law: &'l Law, others: &[TermId], f: &'l Expr, of: Option<Sv<'l>>) -> R<(TermId, TermId)> {
        let (path, own, handled) = (std::mem::take(&mut self.path), self.own, self.handled);
        let (calls, hidden) = (self.calls.len(), self.hidden);
        self.first_hidden = None;
        let asked = self.asked.replace(Vec::new());
        let named = |(p, &v): (&'l spec_lang_lir::Param, &TermId)| Local {
            name: Rc::from(p.name.as_str()),
            value: Sv::T(v),
            check: None,
        };
        let locals = law.others().zip(others).map(named).collect();
        // No state is read but those of the worlds a law is given.
        let mut fl = Flow { live: Terms::TRUE, locals, world: Vec::new(), fails: Vec::new(), returns: Vec::new() };
        let value = self.expr(&mut fl, f).and_then(|v| match of {
            Some(of) => self.apply(&mut fl, &v, vec![of], f.span),
            None => Ok(v),
        });
        let value = value.and_then(|v| if fl.live == Terms::FALSE { Ok(Terms::FALSE) } else { self.term(&v) });
        self.path = path;
        (self.own, self.handled) = (own, handled);
        self.calls.truncate(calls);
        let mut all = std::mem::replace(&mut self.asked, asked).unwrap_or_default();
        all.push(fl.live);
        if self.hidden != hidden {
            return lost(law.info.span, HIDES);
        }
        let answers = self.terms.and(&all)?;
        Ok((answers, self.terms.and(&[answers, value?])?))
    }

    /// What was learned since `from` about `these`, any values at all, said of every value. Not what speaks of a variable
    /// made on the way: that is one value, chosen for these.
    fn of_all(&mut self, from: usize, these: &[TermId]) -> R<()> {
        let mut newest = 0;
        for &v in these {
            newest = newest.max(self.terms.bank.vars(v)?);
        }
        for entry in self.log.split_off(from) {
            match entry {
                Entry::Fact { term, since: since @ (Since::Always | Since::Machine), .. } => {
                    if these.is_empty() || self.terms.bank.vars(term)? <= newest {
                        let every = self.for_every(these, term)?;
                        self.fact(every, since);
                    }
                }
                Entry::Fact { since: Since::Here, .. } | Entry::Claim(_) => return Err(Fault::DoesNotFollow.into()),
            }
        }
        Ok(())
    }

    /// `body` for every value of these variables.
    pub fn for_every(&mut self, these: &[TermId], body: TermId) -> R {
        let mut out = body;
        for &v in these.iter().rev() {
            out = self.terms.forall(v, out)?;
        }
        Ok(out)
    }

    /// Two worlds are the same: every state somebody can look at is.
    pub(super) fn same_world(&mut self, a: &[TermId], b: &[TermId]) -> R {
        let mut all = Vec::new();
        for ((s, &x), &y) in self.lir.states.iter().zip(a).zip(b) {
            if s.role != StateRole::Kernel {
                all.push(self.terms.eq(x, y)?);
            }
        }
        Ok(self.terms.and(&all)?)
    }

    /// What a law asks of a trace and of its parts, which are no values of the kernel's.
    pub(super) fn of_trace(&mut self, op: Prim, args: &[Sv<'l>]) -> Option<R<Sv<'l>>> {
        Some(match (op, args) {
            (Prim::StepEvent, [Sv::Step(s)]) => Ok(Sv::Event(s.event.clone())),
            (Prim::StepReply, [Sv::Step(s)]) => Ok(Sv::Reply(s.reply.0, Rc::new(s.reply.1.clone()))),
            (Prim::StepBefore, [Sv::Step(s)]) => Ok(Sv::World(s.before.clone())),
            (Prim::StepAfter, [Sv::Step(s)]) => Ok(Sv::World(s.after.clone())),
            (Prim::Eq | Prim::Ne, [Sv::World(a), Sv::World(b)]) => self.same_world(a, b).and_then(|same| {
                let t = if op == Prim::Eq { same } else { self.terms.not(same)? };
                Ok(Sv::T(t))
            }),
            _ => return None,
        })
    }

    pub(super) fn state_of(&self, world: &[TermId], state: StateId) -> R {
        world.get(state.index()).copied().ok_or(Gone::Fault(Fault::IllSorted))
    }
}
