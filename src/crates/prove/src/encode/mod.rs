//! A body of the LIR as terms: what it gives, what it changes, when it fails, and what it claims on the way.
//! **Trusted**, and audited (`audit.rs`): the kernel proves what is written here, not what the program says.
//!
//! **The promise.** For every run of the evaluator that starts from values of the declared types there is an
//! interpretation of the variables and symbols which makes every [`Entry::Fact`] true, and under which the path of a
//! claim is true when the run comes to it, and its goal is true when the run gets past it. So a goal that follows from
//! the facts and the path before it holds in every run. What this module does not understand becomes a value nobody
//! knows anything about ([`Encoder::unknown`]): fewer claims are proven then, never a wrong one.
//!
//! One pass covers all paths at once. [`Flow::live`] says when the code still runs; a branch is entered with a
//! condition, and where two meet each variable is an `Ite` of what they made of it.
//!
//! | File | Holds |
//! |---|---|
//! | `expr.rs` `pattern.rs` | expressions; patterns |
//! | `stmt.rs` `place.rs` | statements and loops; writes |
//! | `writes.rs` | which places a piece may write that is not followed step by step |
//! | `call.rs` | calls of functions and rules, unfolded; `@pre` and `@post` |
//! | `law.rs` | a step of a trace, and what a law says of it |
//! | `types.rs` | that a value is of a declared type |
//! | `prim.rs` `number.rs` `list.rs` | the operations |

mod call;
mod expr;
pub mod law;
mod list;
mod number;
mod pattern;
mod place;
mod prim;
mod stmt;
mod types;
mod writes;

use crate::claim::{Claim, End, Kind, Owed};
use crate::sorts::Sorts;
use crate::term::{Made, Terms};
use crate::value;
use crate::words;
use list::View;
use spec_lang_ir::{ConstId, FnId, RuleId, StateId, TypeId};
use spec_lang_lir::eval::value::Value;
use spec_lang_lir::eval::{Env, Machine};
use spec_lang_lir::facts::Facts;
use spec_lang_lir::node::Lambda;
use spec_lang_lir::{ClaimId, CopyOf, DTy, LTy, Lir, Param, Prim};
use spec_lang_proof::{Fault, Op, SortId, TermId};
use spec_lang_syntax::Span;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// The version of the encoding, part of every `proven` row as `encode@VERSION`.
pub const VERSION: u32 = 10;

/// How many calls may be unfolded for one declaration.
const UNFOLD: u32 = 400;
/// How many terms one declaration may take.
const TERMS: usize = 200_000;

/// Why a piece of a body has no terms.
#[derive(Clone, Debug)]
pub enum Gone {
    /// A form this module does not say anything about.
    Lost { span: Option<Span>, what: String },
    /// A defect of this module.
    Fault(Fault),
}

impl From<Fault> for Gone {
    fn from(f: Fault) -> Gone {
        Gone::Fault(f)
    }
}

type R<T = TermId> = Result<T, Gone>;

fn lost<T>(span: Span, what: impl Into<String>) -> R<T> {
    Err(Gone::Lost { span: Some(span), what: what.into() })
}

/// The value of an expression on every path at once.
#[derive(Clone, Debug)]
pub(crate) enum Sv<'l> {
    T(TermId),
    /// A list, as the members of a collection it was made of.
    View(Rc<View>),
    Fun(Rc<Fun<'l>>),
    /// A function that is one of several.
    SomeFun,
    /// What only a law looks at: a world, by state; a step; its call; its reply, with the type that has.
    World(Rc<[TermId]>),
    Step(Rc<law::Seen>),
    Event(Rc<law::Event>),
    Reply(TermId, Rc<LTy>),
    /// Nothing comes here.
    Dead,
}

#[derive(Debug)]
pub(crate) struct Fun<'l> {
    lambda: &'l Lambda,
    captured: Vec<Local<'l>>,
}

#[derive(Clone, Debug)]
pub(crate) struct Local<'l> {
    name: Rc<str>,
    value: Sv<'l>,
    /// The type written on it, which every write to it is held to.
    check: Option<&'l DTy>,
}

/// Where a body stands, on every path at once. Nothing copies one whole: of a body of many calls each would copy the ways
/// out of all those before it.
#[derive(Debug)]
pub(crate) struct Flow<'l> {
    /// When the code still runs here, given that it came into the branch it is in.
    live: TermId,
    locals: Vec<Local<'l>>,
    world: Vec<TermId>,
    /// The ways out by a failure, each where the others are not.
    fails: Vec<Left<'l>>,
    /// The ways out by a `return`.
    returns: Vec<Left<'l>>,
}

impl<'l> Flow<'l> {
    /// A flow at the same place, without a way out yet.
    fn place(&self) -> Flow<'l> {
        let (locals, world) = (self.locals.clone(), self.world.clone());
        Flow { live: self.live, locals, world, fails: Vec::new(), returns: Vec::new() }
    }

    /// Goes on where `end` stands, which began at this place. Its ways out come after those there are.
    fn go_on(&mut self, end: Flow<'l>) {
        (self.live, self.locals, self.world) = (end.live, end.locals, end.world);
        self.fails.extend(end.fails);
        self.returns.extend(end.returns);
    }
}

/// One way out of a body.
#[derive(Debug)]
pub(crate) struct Left<'l> {
    when: TermId,
    /// The failure, or what is returned.
    value: Sv<'l>,
    locals: Vec<Local<'l>>,
    world: Vec<TermId>,
}

/// What stands behind a symbol, for whoever wants to know its value on a run.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Meaning {
    /// What the evaluator's primitive gives on arguments of these types.
    Prim(Prim, Vec<LTy>, LTy),
    /// The text of a value of the type.
    Show(LTy),
    /// Texts, one behind the other.
    Joined,
    /// What the function gives on its arguments and the states; whether it fails; with what.
    Fn(FnId),
    FnFails(FnId),
    FnFailure(FnId),
    /// Whether a value meets the claim; whether it is of the declared type.
    Claim(ClaimId),
    Is(DTy),
}

/// What is known, in the order it was learned.
#[derive(Clone, Debug)]
pub enum Entry {
    Fact {
        term: TermId,
        /// When a run is where it was learned, all of these. Of every other run it holds, and that shows nothing.
        path: Vec<TermId>,
        since: Since,
        /// The members it speaks of.
        each: Vec<TermId>,
        /// The claim it is, where somebody else answers for it.
        owed: Option<Owed>,
        /// Where the code is that says it.
        at: Option<Span>,
    },
    Claim(Claim),
}

/// One way that a run may go on: into a branch, or out of what is worked out, with a failure.
#[derive(Clone, Debug)]
pub struct Way {
    /// How many entries of the log are before it.
    pub at: usize,
    /// It is taken when all of these hold.
    pub when: Vec<TermId>,
    /// What runs first on it, and nowhere else.
    pub runs: Option<Span>,
    /// What it leaves, for the report.
    pub from: Option<Span>,
    pub to: To,
    /// It is a guard that stands there, which has a value either way.
    pub asks: bool,
    /// What has a value in every run that goes there, and in others: the condition of the branch that it is or is in.
    pub needs: Option<Span>,
    /// It is in the text of the declaration that is looked at, and not in what that calls.
    pub own: bool,
    /// It is a refusal that no text says: of an `@access`, to a write.
    pub refuses: bool,
}

impl Way {
    /// What has a value, or is done, in a run that goes there, and in no other.
    pub(crate) fn text(&self) -> Option<Span> {
        self.runs.or(self.from.filter(|_| self.to == To::On && !self.asks))
    }
}

/// Where a way leads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum To {
    /// Into a branch, or past it.
    Branch,
    /// Out: what stands there fails, or refuses.
    Failure,
    /// On, behind what could have failed or refused there.
    On,
}

/// From when on a fact holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Since {
    /// On every run, from its start.
    Always,
    /// On a run that is not ended before here: a check that somebody else answers for has passed.
    Here,
    /// On every run of a machine, whose memory has an end, for it speaks of what the run began with. Only for
    /// [`Kind::Fits`] and [`Kind::Room`].
    Machine,
}

/// A piece that was not looked into, with the claims in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotSeen {
    pub span: Option<Span>,
    pub what: String,
}

#[derive(Debug)]
pub struct Encoder<'l> {
    pub lir: &'l Lir,
    facts: &'l Facts,
    pub terms: Terms,
    pub sorts: Sorts<'l>,
    pub log: Vec<Entry>,
    /// By symbol.
    pub meanings: BTreeMap<u32, Meaning>,
    symbols: BTreeMap<Meaning, u32>,
    pub not_seen: Vec<NotSeen>,
    /// The holes a run may come to, `m.later?name`, each with the length of the log there: what is claimed after it is
    /// claimed of the runs that do not.
    pub holes: Vec<(usize, String)>,
    /// The ways a run may go, in the order they were looked at.
    pub ways: Vec<Way>,
    /// Those of the branches that were entered of which nothing was looked at yet.
    entered: Vec<usize>,
    /// The condition of the branch around here, where a text says one.
    decided: Option<Span>,
    /// What is looked at, and when a run comes to it that is on the path.
    now: Option<Span>,
    live: TermId,
    /// How a run may end in what is called without a fact that says so: a number that does not fit is no broken promise.
    pub elsewhere: Vec<End>,
    /// How many pieces, also of what is called, a run may be stopped in without an entry that says so.
    pub hidden: u32,
    /// The first of them since somebody took it, for a person.
    pub(crate) first_hidden: Option<NotSeen>,
    /// What stands for the arguments and the world, as far as it came.
    pub inputs: Inputs,
    machine: Machine<'l>,
    consts: BTreeMap<ConstId, TermId>,
    /// The conditions of the branches around here.
    path: Vec<TermId>,
    /// The members the lambdas and loops around here are looked at with.
    under: Vec<TermId>,
    /// What is being unfolded around here.
    calls: Vec<Callee>,
    /// Who called the rule whose body this is; `None` in the declaration that is looked at.
    caller: Option<call::By>,
    /// Whose defaults are worked out around here.
    defaults: Vec<Callee>,
    /// Whose contracts are.
    asking: Vec<Callee>,
    unfolded: u32,
    /// How many entries of the log are what is known of the states at the start.
    of_states: usize,
    /// And of all inputs.
    pub(crate) of_inputs: usize,
    /// Whether what is claimed here is claimed by the declaration that is looked at.
    own: bool,
    /// How many handlers of failures stand around here.
    handled: u32,
    /// What a piece claims, where that is a part of what it says and not a claim of its own.
    asked: Option<Vec<TermId>>,
    /// How many values nobody knows anything about were made.
    unknowns: u32,
    names: BTreeMap<String, u32>,
    /// The declaration that is looked at.
    decl: String,
    stated: Stated,
    /// What each rule may write, once somebody asked.
    writes: BTreeMap<RuleId, BTreeSet<StateId>>,
    /// Whether a function gives the same in the same world, once somebody asked.
    the_same: BTreeMap<FnId, bool>,
}

/// What was said of values and their types. Its facts are in the log, once.
#[derive(Clone, Debug, Default)]
pub(crate) struct Stated {
    conforming: BTreeMap<(TermId, DTy), TermId>,
    unfolded_types: BTreeSet<(TermId, TypeId)>,
}

/// Every write of a state, in a program that has a `flow` anywhere: whether that forbids it nobody looks into.
pub(crate) const FLOW_WRITES: &str = "a write that a `flow` may forbid";
/// `random.int(..)`, `Id.fresh()`.
pub(crate) const CORE_CALLS: &str = "an operation of the kernel";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Callee {
    Fn(FnId),
    Rule(RuleId),
}

/// The start of a declaration: what stands for its arguments and for the world.
#[derive(Clone, Debug, Default)]
pub struct Inputs {
    pub args: Vec<TermId>,
    pub world: Vec<TermId>,
}

/// How a declaration ends, for the audit.
#[derive(Clone, Debug)]
pub struct Outcome {
    /// It gives a value, or it fails; a run that does neither was stopped by a claim.
    pub gives: TermId,
    pub value: Option<TermId>,
    pub failure: Option<TermId>,
    pub world: Vec<TermId>,
}

impl<'l> Encoder<'l> {
    /// `None` when the initial world has no value to start a machine from.
    pub fn new(lir: &'l Lir, facts: &'l Facts, decl: &str) -> Option<Encoder<'l>> {
        let mut terms = Terms::default();
        let sorts = Sorts::new(lir, &mut terms).ok()?;
        Some(Encoder {
            lir,
            facts,
            terms,
            sorts,
            log: Vec::new(),
            meanings: BTreeMap::new(),
            symbols: BTreeMap::new(),
            not_seen: Vec::new(),
            holes: Vec::new(),
            ways: Vec::new(),
            entered: Vec::new(),
            decided: None,
            now: None,
            live: Terms::TRUE,
            elsewhere: Vec::new(),
            hidden: 0,
            first_hidden: None,
            inputs: Inputs::default(),
            machine: Machine::new(lir).ok()?,
            consts: BTreeMap::new(),
            path: Vec::new(),
            under: Vec::new(),
            calls: Vec::new(),
            caller: None,
            defaults: Vec::new(),
            asking: Vec::new(),
            unfolded: 0,
            of_states: 0,
            of_inputs: 0,
            own: true,
            handled: 0,
            asked: None,
            unknowns: 0,
            names: BTreeMap::new(),
            decl: decl.to_string(),
            stated: Stated::default(),
            writes: BTreeMap::new(),
            the_same: BTreeMap::new(),
        })
    }

    /// What was stated up to here.
    pub(crate) fn stated(&self) -> Stated {
        self.stated.clone()
    }

    /// Goes on as if no more was stated: the facts of anything else are written again where they are needed.
    pub(crate) fn state_again(&mut self, from: &Stated) {
        self.stated.clone_from(from);
    }

    /// The claims of a function, for any arguments of its types in any world of its types.
    pub fn function(&mut self, f: FnId) -> R<(Inputs, Outcome)> {
        let d = self.lir.func(f);
        let (mut fl, inputs) = self.start(Some(d.info.span), &d.params, d.copy_of.as_ref())?;
        fl.locals = locals(&d.params, &inputs.args);
        self.calls.push(Callee::Fn(f));
        let value = self.body_of_fn(&mut fl, f)?;
        self.calls.pop();
        Ok((inputs, self.outcome(fl, value)?))
    }

    /// The same of a rule.
    pub fn rule(&mut self, r: RuleId) -> R<(Inputs, Outcome)> {
        let d = self.lir.rule(r);
        let (mut fl, inputs) = self.start(Some(d.info.span), &d.params, None)?;
        fl.locals = locals(&d.params, &inputs.args);
        self.calls.push(Callee::Rule(r));
        let value = self.body_of_rule(&mut fl, r)?;
        self.calls.pop();
        Ok((inputs, self.outcome(fl, value)?))
    }

    /// `of`: the declaration that begins, which those who call it owe values of its types.
    fn start(&mut self, of: Option<Span>, params: &'l [Param], copy: Option<&'l CopyOf>) -> R<(Flow<'l>, Inputs)> {
        let lir = self.lir;
        let mut inputs = Inputs::default();
        for s in &lir.states {
            let v = self.input(&s.ty)?;
            self.typed(v, &s.check)?;
            inputs.world.push(v);
        }
        self.of_states = self.log.len();
        for p in params {
            let v = self.input(&p.ty)?;
            let term = self.conform(v, &p.check)?;
            if term != Terms::TRUE {
                let says = format!("argument `{}`: ", p.name);
                let owed = of.map(|span| Owed { at: None, end: End::Stop { code: "E-CLAIM", span, says } });
                let (path, each) = (Vec::new(), Vec::new());
                self.log.push(Entry::Fact { term, path, since: Since::Always, each, owed, at: of });
            }
            inputs.args.push(v);
        }
        self.of_inputs = self.log.len();
        for ((state, _), &seen) in copy.iter().flat_map(|c| &c.views).zip(&inputs.args) {
            self.some_rows_of(seen, inputs.world[state.index()], &lir.state(*state).check)?;
        }
        self.inputs = inputs.clone();
        // What the types of the inputs ask is no way that a run goes.
        self.ways.clear();
        self.entered.clear();
        let live = Terms::TRUE;
        let flow =
            Flow { live, locals: Vec::new(), world: inputs.world.clone(), fails: Vec::new(), returns: Vec::new() };
        Ok((flow, inputs))
    }

    /// What is known where so many entries of the log are, each with its place there. `of_a_machine`: also what holds for want
    /// of memory.
    pub(crate) fn known_at(&mut self, at: usize, of_a_machine: bool) -> Made<Vec<(TermId, usize)>> {
        let mut known = Vec::new();
        for n in 0..at.min(self.log.len()) {
            match &self.log[n] {
                Entry::Fact { term, since, .. } if *since != Since::Machine || of_a_machine => known.push((*term, n)),
                // A run that broke one did not get here. Of numbers that is not so: a machine holds more than is asked for.
                Entry::Claim(c) if c.kind != Kind::Fits => known.push((self.terms.implies(c.path, c.goal)?, n)),
                Entry::Fact { .. } | Entry::Claim(_) => {}
            }
        }
        known.retain(|(t, _)| *t != Terms::TRUE);
        Ok(known)
    }

    /// Drops what is known of the states that nothing else speaks of. It would be looked at in every question and on every
    /// run, and knowing less proves nothing that is false.
    pub fn forget_states(&mut self, outcome: Option<&Outcome>) -> R<()> {
        let (mut seen, mut spoken) = (BTreeSet::new(), BTreeSet::new());
        for entry in &self.log[self.of_states..] {
            match entry {
                Entry::Fact { term, .. } => self.terms.vars_in(*term, &mut seen, &mut spoken)?,
                Entry::Claim(c) => {
                    self.terms.vars_in(c.path, &mut seen, &mut spoken)?;
                    self.terms.vars_in(c.goal, &mut seen, &mut spoken)?;
                }
            }
        }
        if let Some(o) = outcome {
            let written = o.world.iter().zip(&self.inputs.world).filter(|(now, was)| now != was).map(|(now, _)| *now);
            for t in [Some(o.gives), o.value, o.failure].into_iter().flatten().chain(written) {
                self.terms.vars_in(t, &mut seen, &mut spoken)?;
            }
        }
        // A fact of one state may speak of another.
        let mut facts = Vec::with_capacity(self.of_states);
        for entry in &self.log[..self.of_states] {
            let mut vars = BTreeSet::new();
            if let Entry::Fact { term, .. } = entry {
                self.terms.vars_in(*term, &mut BTreeSet::new(), &mut vars)?;
            }
            facts.push(vars);
        }
        loop {
            let before = spoken.len();
            for vars in &facts {
                if !vars.is_disjoint(&spoken) {
                    spoken.extend(vars);
                }
            }
            if spoken.len() == before {
                break;
            }
        }
        let (mut facts, before) = (facts.into_iter(), self.log.len());
        self.log.retain(|_| facts.next().is_none_or(|vars| vars.is_empty() || !vars.is_disjoint(&spoken)));
        let gone = before - self.log.len();
        self.of_inputs -= gone;
        self.holes.iter_mut().for_each(|(at, _)| *at -= gone);
        self.ways.iter_mut().for_each(|w| w.at -= gone);
        self.of_states = 0;
        Ok(())
    }

    fn input(&mut self, t: &LTy) -> R {
        let sort = self.sorts.sort(&mut self.terms, t)?;
        Ok(self.terms.var(sort)?)
    }

    /// States that a value is of its declared type.
    fn typed(&mut self, v: TermId, t: &DTy) -> R<()> {
        let term = self.conform(v, t)?;
        self.fact(term, Since::Always);
        Ok(())
    }

    fn outcome(&mut self, mut fl: Flow<'l>, value: Sv<'l>) -> R<Outcome> {
        let gives = fl.live;
        let value = match value {
            Sv::Dead | Sv::Fun(_) | Sv::SomeFun => None,
            v => Some(self.term(&v)?),
        };
        let fails = std::mem::take(&mut fl.fails);
        let world = fl.world.clone();
        let failure = match self.gather(fails)? {
            Some((_, Sv::T(t), ..)) => Some(t),
            _ => None,
        };
        Ok(Outcome { gives, value, failure, world })
    }

    // ---- what is known

    fn fact(&mut self, term: TermId, since: Since) {
        if term != Terms::TRUE {
            let (mut path, each) = (self.path.clone(), self.under.clone());
            path.push(self.live);
            self.log.push(Entry::Fact { term, path, since, each, owed: None, at: self.now });
        }
    }

    /// When the code runs here.
    fn here(&mut self, fl: &Flow<'l>) -> R {
        let mut all = self.path.clone();
        all.push(fl.live);
        Ok(self.terms.and(&all)?)
    }

    /// `goal` is owed here; a run gets past only when it holds.
    fn claim(&mut self, fl: &Flow<'l>, goal: TermId, kind: Kind, span: Span, end: End, name: &str) -> R<()> {
        let path = self.here(fl)?;
        if let Some(asked) = &mut self.asked {
            // A run may be stopped inside of what is asked, and not where the answer is owed.
            self.elsewhere.push(end);
            if kind.stops_a_call() && goal != Terms::TRUE {
                let term = self.terms.implies(path, goal)?;
                asked.push(term);
            }
            return Ok(());
        }
        if !self.own {
            if kind.promised() {
                let term = self.terms.implies(path, goal)?;
                let (each, owed) = (self.under.clone(), Some(Owed { at: Some(span), end }));
                self.log.push(Entry::Fact { term, path: vec![path], since: Since::Here, each, owed, at: Some(span) });
            } else {
                self.elsewhere.push(end);
            }
            return Ok(());
        }
        let key = format!("{}#{name}", self.decl);
        let n = self.names.entry(key.clone()).or_default();
        *n += 1;
        let key = if *n == 1 { key } else { format!("{key}~{n}") };
        self.log.push(Entry::Claim(Claim { key, kind, span, end, path, goal, each: self.under.clone() }));
        Ok(())
    }

    /// The code goes on only where `holds`; elsewhere it fails with the built-in error. `kind` says what holds, for the
    /// report; where a handler stands around, the failure is what the author had in mind, and nothing is claimed.
    fn or_fail(&mut self, fl: &mut Flow<'l>, holds: TermId, kind: Kind, span: Span, name: &str) -> R<()> {
        let error = match kind {
            Kind::Divisor => "DivByZero",
            _ => "Missing",
        };
        let (at, ways) = (self.log.len(), self.ways.len());
        if self.handled == 0 && self.own && self.asked.is_none() {
            self.claim(fl, holds, kind, span, End::Fail(error), name)?;
        }
        let failure = self.sorts.failure(&mut self.terms, error, &[], &[])?;
        let around = self.now.replace(span);
        self.leave_unless(fl, holds, failure, true)?;
        self.now = around;
        // It is the way of the runs that break the claim, which is known only of the others.
        self.ways[ways..].iter_mut().for_each(|w| w.at = at);
        Ok(())
    }

    /// A failure wherever `holds` does not. Of what is not worked out the terms leave open whether it fails: there it `can`
    /// only where its text has a failure, and what cannot is no way that a run may go.
    fn leave_unless(&mut self, fl: &mut Flow<'l>, holds: TermId, failure: TermId, can: bool) -> R<()> {
        let not = self.terms.not(holds)?;
        let when = self.terms.and(&[fl.live, not])?;
        if when != Terms::FALSE {
            if holds != Terms::FALSE && can {
                self.path.push(when);
                self.way(To::Failure);
                self.path.pop();
                self.goes_on(fl, holds)?;
            }
            let left = Left { when, value: Sv::T(failure), locals: fl.locals.clone(), world: fl.world.clone() };
            fl.fails.push(left);
        }
        fl.live = self.terms.and(&[fl.live, holds])?;
        Ok(())
    }

    // ---- values

    /// A value of which nothing is known: another one at each member of what is gone through around here.
    fn unknown(&mut self, sort: SortId) -> R {
        if self.asked.is_some() {
            return Err(Gone::Lost { span: None, what: "a value nothing is known of, in a claim".into() });
        }
        self.chosen(sort)
    }

    /// A value that the terms do not work out, of which facts will be stated.
    fn chosen(&mut self, sort: SortId) -> R {
        self.unknowns += 1;
        self.some(sort)
    }

    /// A value that is some function of the members around here, of which facts will be stated.
    fn some(&mut self, sort: SortId) -> R {
        if self.under.is_empty() {
            return Ok(self.terms.var(sort)?);
        }
        let symbol = self.terms.symbol();
        let under = self.under.clone();
        Ok(self.terms.app(symbol, &under, sort)?)
    }

    fn unknown_of(&mut self, t: &LTy) -> R {
        let sort = self.sorts.sort(&mut self.terms, t)?;
        self.unknown(sort)
    }

    /// What `meaning` gives on these arguments.
    fn means(&mut self, meaning: Meaning, args: &[TermId], sort: SortId) -> R {
        let symbol = match self.symbols.get(&meaning) {
            Some(&n) => n,
            None => {
                let n = self.terms.symbol();
                self.symbols.insert(meaning.clone(), n);
                self.meanings.insert(n, meaning);
                n
            }
        };
        Ok(self.terms.app(symbol, args, sort)?)
    }

    /// The value as a term.
    fn term(&mut self, v: &Sv<'l>) -> R {
        match v {
            Sv::T(t) => Ok(*t),
            Sv::View(view) => self.list_of(view),
            Sv::Fun(_) | Sv::SomeFun => Err(Gone::Lost { span: None, what: "a function kept as a value".into() }),
            Sv::Reply(t, _) => Ok(*t),
            Sv::World(_) | Sv::Step(_) | Sv::Event(_) => {
                Err(Gone::Lost { span: None, what: "a part of a trace kept as a value".into() })
            }
            Sv::Dead => Err(Gone::Lost { span: None, what: "a value of code that never runs".into() }),
        }
    }

    fn constant(&mut self, c: ConstId, span: Span) -> R {
        if let Some(&t) = self.consts.get(&c) {
            return Ok(t);
        }
        let k = self.lir.constant(c);
        let Ok(v) = self.machine.eval(&mut Env::default(), &k.value) else {
            return lost(span, format!("the constant `{}`, which has no value", k.info.name));
        };
        let t = self.of_value(&v, &k.ty, span)?;
        self.consts.insert(c, t);
        Ok(t)
    }

    fn of_value(&mut self, v: &Value<'l>, t: &LTy, span: Span) -> R {
        let Some(v) = value::val(&mut self.sorts, &mut self.terms, v, t)? else {
            return lost(span, "a value no term stands for");
        };
        let sort = self.sorts.sort(&mut self.terms, t)?;
        Ok(value::quote(&mut self.sorts, &mut self.terms, &v, sort)?)
    }

    /// What the terms speak of that has a name and no more: operations and calls of which only some facts are stated.
    pub fn opaque(&self, of: &[TermId]) -> Vec<String> {
        let mut out = BTreeSet::new();
        let mut seen = BTreeSet::new();
        let mut work = of.to_vec();
        while let Some(t) = work.pop() {
            if !seen.insert(t) {
                continue;
            }
            let Ok(term) = self.terms.op(t) else { continue };
            work.extend(&term.args);
            let Op::App(n, _) = term.op else { continue };
            match self.meanings.get(&n) {
                Some(Meaning::Prim(op, ..)) => _ = out.insert(words::operation(*op)),
                Some(Meaning::Show(_) | Meaning::Joined) => _ = out.insert("the text made here".to_string()),
                Some(Meaning::Fn(f) | Meaning::FnFails(f) | Meaning::FnFailure(f)) => {
                    out.insert(words::given_by(self.lir, *f));
                }
                Some(Meaning::Claim(c)) => _ = out.insert(format!("`{}`", self.lir.claim(*c).text)),
                Some(Meaning::Is(_)) | None => {}
            }
        }
        out.into_iter().collect()
    }

    // ---- branches

    /// Whether the kernel's index is being kept now. No program says that text and none of it fails, so it has no branch.
    /// What a start refuses is one: whoever calls it declares `KeyReused`.
    fn is_upkeep(&self) -> bool {
        let keeps = |c: &Callee| match (c, &self.lir.kernel) {
            (Callee::Rule(r), Some(k)) => k.keeps_index(*r),
            _ => false,
        };
        self.calls.iter().any(keeps)
    }

    /// The one that is on the path now.
    fn way(&mut self, to: To) {
        if self.is_upkeep() {
            return;
        }
        let (at, when) = (self.log.len(), self.path.clone());
        let (from, needs, own) = (self.now, self.decided, self.own);
        self.ways.push(Way { at, when, runs: None, from, to, asks: false, needs, own, refuses: false });
    }

    /// The way behind what may fail or refuse. A run that has the value of what stands here went there.
    fn goes_on(&mut self, fl: &Flow<'l>, holds: TermId) -> R<()> {
        let on = self.terms.and(&[fl.live, holds])?;
        self.path.push(on);
        self.way(To::On);
        self.path.pop();
        Ok(())
    }

    /// The flow inside a branch that is taken when `when` holds.
    fn enter(&mut self, fl: &Flow<'l>, when: TermId) -> R<Flow<'l>> {
        let entry = self.terms.and(&[fl.live, when])?;
        self.path.push(entry);
        if when != Terms::TRUE && entry != Terms::FALSE && !self.is_upkeep() {
            self.entered.push(self.ways.len());
            self.way(To::Branch);
        }
        let live = if entry == Terms::FALSE { Terms::FALSE } else { Terms::TRUE };
        Ok(Flow { live, ..fl.place() })
    }

    /// Ends a branch: its ways out are ways out of what is around it.
    fn exit(&mut self, fl: &mut Flow<'l>, inner: &mut Flow<'l>) -> R<()> {
        let entry = self.path.pop().unwrap_or(Terms::TRUE);
        self.entered.clear();
        for (from, to) in [(&mut inner.fails, &mut fl.fails), (&mut inner.returns, &mut fl.returns)] {
            for mut left in from.drain(..) {
                left.when = self.terms.and(&[entry, left.when])?;
                if left.when != Terms::FALSE {
                    to.push(left);
                }
            }
        }
        Ok(())
    }

    /// What two branches made of the flow they came from, the first taken when `when` holds.
    fn join(&mut self, fl: &mut Flow<'l>, when: TermId, then: Flow<'l>, els: Flow<'l>) -> R<()> {
        fl.locals = self.pick_locals(when, (then.live, &then.locals), (els.live, &els.locals))?;
        fl.world = self.pick_world(when, (then.live, &then.world), (els.live, &els.world))?;
        let live = self.terms.ite(when, then.live, els.live)?;
        fl.live = self.terms.and(&[fl.live, live])?;
        Ok(())
    }

    fn pick_locals(
        &mut self,
        when: TermId,
        (then_live, then): (TermId, &[Local<'l>]),
        (els_live, els): (TermId, &[Local<'l>]),
    ) -> R<Vec<Local<'l>>> {
        let mut out = Vec::with_capacity(then.len());
        for (a, b) in then.iter().zip(els) {
            let value = self.pick(when, (then_live, a.value.clone()), (els_live, b.value.clone()))?;
            out.push(Local { name: a.name.clone(), value, check: a.check });
        }
        Ok(out)
    }

    fn pick_world(
        &mut self,
        when: TermId,
        (then_live, then): (TermId, &[TermId]),
        (els_live, els): (TermId, &[TermId]),
    ) -> R<Vec<TermId>> {
        let mut out = Vec::with_capacity(then.len());
        for (&a, &b) in then.iter().zip(els) {
            out.push(match () {
                () if then_live == Terms::FALSE => b,
                () if els_live == Terms::FALSE => a,
                () => self.terms.ite(when, a, b)?,
            });
        }
        Ok(out)
    }

    /// The one value or the other, a branch nothing leaves having none.
    fn pick(&mut self, when: TermId, (a_live, a): (TermId, Sv<'l>), (b_live, b): (TermId, Sv<'l>)) -> R<Sv<'l>> {
        if a_live == Terms::FALSE || matches!(a, Sv::Dead) {
            return Ok(b);
        }
        if b_live == Terms::FALSE || matches!(b, Sv::Dead) {
            return Ok(a);
        }
        match (&a, &b) {
            (Sv::Fun(x), Sv::Fun(y)) if Rc::ptr_eq(x, y) => Ok(a),
            (Sv::View(x), Sv::View(y)) if Rc::ptr_eq(x, y) => Ok(a),
            (Sv::Fun(_) | Sv::SomeFun, _) | (_, Sv::Fun(_) | Sv::SomeFun) => Ok(Sv::SomeFun),
            // Each is one place of a trace, and nothing is written to it.
            (Sv::Step(x), Sv::Step(y)) if Rc::ptr_eq(x, y) => Ok(a),
            (Sv::Event(x), Sv::Event(y)) if Rc::ptr_eq(x, y) => Ok(a),
            (Sv::Reply(x, ty), Sv::Reply(y, _)) => Ok(Sv::Reply(self.terms.ite(when, *x, *y)?, ty.clone())),
            (Sv::World(x), Sv::World(y)) if x == y => Ok(a),
            (Sv::World(x), Sv::World(y)) => {
                let both: Vec<(TermId, TermId)> = x.iter().copied().zip(y.iter().copied()).collect();
                let each = both.into_iter().map(|(x, y)| self.terms.ite(when, x, y)).collect::<Result<Vec<_>, _>>()?;
                Ok(Sv::World(each.into()))
            }
            _ => {
                let (x, y) = (self.term(&a)?, self.term(&b)?);
                Ok(Sv::T(self.terms.ite(when, x, y)?))
            }
        }
    }

    /// Ways out that exclude each other as one: when any is taken, and then what it leaves.
    fn gather(&mut self, ways: Vec<Left<'l>>) -> R<Option<Ended<'l>>> {
        let mut ways = ways.into_iter().rev();
        let Some(last) = ways.next() else { return Ok(None) };
        let mut out: Ended<'l> = (last.when, last.value, last.locals, last.world);
        for way in ways {
            let live = Terms::TRUE;
            let value = self.pick(way.when, (live, way.value), (live, out.1))?;
            let locals = self.pick_locals(way.when, (live, &way.locals), (live, &out.2))?;
            let world = self.pick_world(way.when, (live, &way.world), (live, &out.3))?;
            out = (self.terms.or(&[way.when, out.0])?, value, locals, world);
        }
        Ok(Some(out))
    }

    /// Whether there is room for more.
    fn room(&self, span: Span) -> R<()> {
        if self.terms.bank.size() > TERMS { lost(span, "a body too large to be written as terms") } else { Ok(()) }
    }
}

/// When, the value, the locals, the world.
type Ended<'l> = (TermId, Sv<'l>, Vec<Local<'l>>, Vec<TermId>);

impl Outcome {
    /// Every term of it.
    pub fn terms(&self) -> impl Iterator<Item = TermId> {
        [Some(self.gives), self.value, self.failure].into_iter().flatten().chain(self.world.iter().copied())
    }
}

/// The bound a [`Kind::Fits`] claim asks for: far inside 128 bits, so that the arithmetic of the proof stays inside too.
pub const FITS: i128 = 1 << 120;

fn locals<'l>(params: &'l [Param], args: &[TermId]) -> Vec<Local<'l>> {
    let one = |(p, &a): (&'l Param, &TermId)| Local {
        name: Rc::from(p.name.as_str()),
        value: Sv::T(a),
        check: Some(&p.check),
    };
    params.iter().zip(args).map(one).collect()
}
