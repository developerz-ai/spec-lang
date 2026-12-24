//! The part no certificate covers: whether the terms say what the program does.
//!
//! Drawn runs of the evaluator, each held against the terms at the same start: how the run ended is what the terms say,
//! its value, its failure and its world are theirs, every fact is true, and a run that was stopped was stopped by a claim
//! the terms call false there. A difference is a defect of this toolchain (`E-PROVE-AUDIT`), and nothing of the
//! declaration is proven then. The same runs try to break each claim, whoever says that it is proven.

use crate::claim::{End, Kind};
use crate::draw::{self, Decl, Ended, Ran, Start};
use crate::encode::{Encoder, Entry, Inputs, Outcome, Since};
use crate::model::Model;
use crate::term::Terms;
use crate::value::{Val, val};
use spec_lang_diag::Diag;
use spec_lang_ir::Mentions;
use spec_lang_lir::LTy;
use spec_lang_lir::eval::value::Value;
use spec_lang_lir::eval::{Call, Machine};
use spec_lang_proof::TermId;
use spec_lang_syntax::Span;
use std::collections::{BTreeMap, BTreeSet};

/// How many times as many starts are drawn while no run has come to a claim that has a proof. Not of a declaration that
/// does not end: with as many runs that took all their steps as there were to be at first, the others are left out.
const MORE: u32 = 20;

/// What the runs of one declaration showed.
#[derive(Clone, Debug, Default)]
pub struct Audit {
    /// Runs that ended, by a value, a failure or a stop.
    pub runs: u32,
    /// Runs that were stopped by nothing a claim is about, or did not start.
    pub undecided: u32,
    /// Of the runs, those that the declaration's own `@pre` let in.
    pub entered: u32,
    /// Facts that no run gave a truth to: they speak of a round of a loop, or of a value that is any.
    pub untried: u32,
    /// Differences between a run and the terms: none, or nothing here is proven.
    pub wrong: Vec<String>,
    /// Of each run that was stopped by a claim, and the terms do not say by which: the ones it may be, by their places in
    /// the log. They are not all true.
    pub one_of: BTreeSet<Vec<usize>>,
}

/// What the runs showed of one claim.
#[derive(Clone, Debug, Default)]
pub struct Seen<'l> {
    /// Runs that came to it: they got past it, or it ended them.
    pub reached: u32,
    pub broken: Option<Broken<'l>>,
    /// Of one that a run breaks: how many calls of the program's tests get past it.
    pub own: usize,
}

/// A run that breaks a claim.
#[derive(Clone, Debug)]
pub struct Broken<'l> {
    pub start: Start<'l>,
    pub says: String,
    /// It starts where the program starts.
    pub from_the_start: bool,
}

/// How a run bears on a claim.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Bears {
    /// It did not come there, or got past.
    Not,
    /// It may have ended there: the terms do not say.
    Maybe,
    /// It ended there.
    Breaks,
}

#[derive(Debug)]
pub struct Auditor<'a, 'l> {
    pub enc: &'a mut Encoder<'l>,
    pub at: &'a Machine<'l>,
    pub decl: Decl,
    pub inputs: &'a Inputs,
    pub outcome: Option<&'a Outcome>,
    /// What may still be looked at: terms, and steps of runs. At 0 no more is tried.
    pub looks: u64,
    /// Runs that took all the steps they have.
    pub endless: u32,
}

/// One run beside the terms.
#[derive(Default)]
struct Look {
    /// Of each claim, by its place in the log: whether the run came to it, and what it showed.
    claims: BTreeMap<usize, (bool, Bears)>,
    facts: BTreeMap<usize, bool>,
    /// How it was stopped, when it was.
    stopped: Option<Diag>,
    ended: bool,
    enters: bool,
    failed: Option<String>,
    wrong: Vec<String>,
}

impl Look {
    /// The claims the run bears on so.
    fn that(&self, b: Bears) -> impl Iterator<Item = usize> {
        self.claims.iter().filter(move |(_, (_, x))| *x == b).map(|(&n, _)| n)
    }
}

impl<'l> Auditor<'_, 'l> {
    /// `runs` drawn runs. Then, for the claims `proved` that none of them came to, and while none got past `@pre`, the
    /// calls that the tests of the program make, `heard`, and more draws, until some run comes. The answer is by the place
    /// of a claim in the log.
    pub fn run(
        &mut self,
        (mentions, heard): (&'l Mentions, &[Call<'l>]),
        proved: &BTreeSet<usize>,
        seed: u64,
        runs: u32,
    ) -> (Audit, BTreeMap<usize, Seen<'l>>) {
        let mut audit = Audit::default();
        let claims = self.enc.log.iter().enumerate().filter(|(_, e)| matches!(e, Entry::Claim(_)));
        let mut seen: BTreeMap<usize, Seen<'l>> = claims.map(|(n, _)| (n, Seen::default())).collect();
        let mut tried = BTreeSet::new();
        for n in 0..runs {
            if self.looks == 0 {
                break;
            }
            let (start, steps) = draw::start(self.at, self.decl, mentions, seed, n);
            self.looks = self.looks.saturating_sub(steps);
            let Some(start) = start else {
                audit.undecided += 1;
                continue;
            };
            self.weigh(start, &mut audit, &mut seen, &mut tried);
        }
        let places = |s: &Self, at: usize| match &s.enc.log[at] {
            Entry::Claim(c) => Some((at, (c.span.file.0, c.span.lo, c.span.hi))),
            Entry::Fact { .. } => None,
        };
        let mut left: BTreeMap<usize, (u32, u32, u32)> = proved.iter().filter_map(|&at| places(self, at)).collect();
        left.retain(|at, _| seen[at].reached == 0);
        let (at, decl) = (self.at, self.decl);
        let own = heard.iter().map(|c| Some(Start { world: c.world.clone(), args: c.args.clone() }));
        let more = (runs..runs.saturating_mul(MORE)).map(|n| draw::start(at, decl, mentions, seed, n));
        for (n, (start, steps)) in own.clone().map(|start| (start, 0)).chain(more).enumerate() {
            if n >= heard.len() && self.endless >= runs {
                break;
            }
            self.looks = self.looks.saturating_sub(steps);
            let Some(start) = start else { continue };
            let shut = audit.runs > 0 && audit.entered == 0;
            if left.is_empty() && !shut || self.looks == 0 {
                break;
            }
            let ran = self.run_from(&start);
            // One that is stopped may be stopped by such a claim, whatever its proof says.
            if self.enters(&ran) && (shut || matches!(ran.ended, Ended::Stops(_)))
                || left.values().any(|place| ran.past.contains(place))
            {
                self.weigh(start, &mut audit, &mut seen, &mut tried);
                left.retain(|at, _| seen[at].reached == 0);
            }
        }
        let mut broken: Vec<_> = seen.iter_mut().filter(|(_, s)| s.broken.is_some()).collect();
        if !broken.is_empty() {
            for start in own.flatten() {
                let ran = self.run_from(&start);
                let ended = matches!(ran.ended, Ended::Gives(_) | Ended::Fails(_));
                for (n, s) in &mut broken {
                    s.own +=
                        usize::from(ended && places(self, **n).is_some_and(|(_, place)| ran.past.contains(&place)));
                }
            }
        }
        let facts = self.enc.log.iter().enumerate().filter(|(_, e)| matches!(e, Entry::Fact { .. }));
        audit.untried = u32::try_from(facts.filter(|(n, _)| !tried.contains(n)).count()).unwrap_or(u32::MAX);
        (audit, seen)
    }

    /// Holds one run against the terms.
    fn weigh(
        &mut self,
        start: Start<'l>,
        audit: &mut Audit,
        seen: &mut BTreeMap<usize, Seen<'l>>,
        tried: &mut BTreeSet<usize>,
    ) {
        let look = self.look(&start);
        tried.extend(look.facts.keys().copied());
        if look.ended || look.stopped.is_some() {
            audit.runs += 1;
            audit.entered += u32::from(look.enters);
        } else {
            audit.undecided += 1;
        }
        for w in &look.wrong {
            if audit.wrong.len() < 3 {
                audit.wrong.push(format!("{}: {w}", draw::call(self.at.lir, self.decl, &start)));
            }
        }
        for (&at, (came, _)) in &look.claims {
            if let (true, Some(s)) = (came, seen.get_mut(&at)) {
                s.reached += 1;
            }
        }
        match self.broken(&look) {
            Some(at) if seen.get(&at).is_some_and(|s| s.broken.is_none()) => {
                let broken = self.smallest(start, at);
                if let Some(s) = seen.get_mut(&at) {
                    s.broken = Some(broken);
                }
            }
            Some(_) => {}
            None if self.enc.hidden == 0 && !self.others_end_so(&look) => {
                let maybe: Vec<usize> = look.that(Bears::Maybe).collect();
                if !maybe.is_empty() {
                    audit.one_of.insert(maybe);
                }
            }
            None => {}
        }
    }

    /// Whether the declaration's own `@pre` let the run in. One that stops there is in when it had begun the body, which
    /// called the declaration again.
    fn enters(&self, ran: &Ran<'l>) -> bool {
        let Ended::Stops(d) = &ran.ended else { return true };
        let lir = self.at.lir;
        let at_own = d.code == Kind::Pre.code() && self.decl.pre(lir).iter().any(|c| d.span == Some(c.span));
        let body = self.decl.body(lir).expr().map(|e| e.span);
        let within = |b: Span| ran.past.iter().any(|&(file, lo, hi)| file == b.file.0 && b.lo <= lo && hi <= b.hi);
        !at_own || body.is_some_and(within)
    }

    fn run_from(&mut self, start: &Start<'l>) -> Ran<'l> {
        let ran = draw::run(self.at, self.decl, start);
        self.looks = self.looks.saturating_sub(ran.steps);
        self.endless += u32::from(ran.steps >= draw::STEPS);
        ran
    }

    fn smallest(&mut self, start: Start<'l>, claim: usize) -> Broken<'l> {
        let (at, decl) = (self.at, self.decl);
        let start = draw::shrink(at, decl, start, |s| {
            let look = self.look(s);
            self.broken(&look) == Some(claim)
        });
        let says = match self.run_from(&start).ended {
            Ended::Stops(d) => d.message,
            Ended::Fails(f) => format!("fails with {}", f.name),
            Ended::Gives(_) | Ended::Undecided => String::new(),
        };
        Broken { from_the_start: start.world == at.world, says, start }
    }

    /// The one claim a run is sure to have ended at.
    fn broken(&self, look: &Look) -> Option<usize> {
        if let Some(sure) = look.that(Bears::Breaks).next() {
            return Some(sure);
        }
        // The terms do not say which: it is the only one that ends a run so, here and in all that is called.
        let mut maybe = look.that(Bears::Maybe);
        match (maybe.next(), maybe.next()) {
            (Some(only), None) if self.enc.hidden == 0 && !self.others_end_so(look) => Some(only),
            _ => None,
        }
    }

    /// Whether something that is called ends a run as this one was.
    fn others_end_so(&self, look: &Look) -> bool {
        if look.stopped.as_ref().is_some_and(|d| self.enc.elsewhere.iter().any(|end| ends_so(end, d))) {
            return true;
        }
        self.enc.log.iter().enumerate().any(|(n, e)| match (e, &look.stopped) {
            (Entry::Fact { owed: Some(o), .. }, Some(d)) => ends_so(&o.end, d) && look.facts.get(&n) != Some(&true),
            // A failure of what is called is no entry.
            (Entry::Fact { owed: Some(_), .. }, None) => true,
            _ => false,
        })
    }

    /// Runs from `start`, and works out the terms there.
    fn look(&mut self, start: &Start<'l>) -> Look {
        let ran = self.run_from(start);
        let mut look = Look {
            claims: BTreeMap::new(),
            facts: BTreeMap::new(),
            stopped: None,
            ended: matches!(ran.ended, Ended::Gives(_) | Ended::Fails(_)),
            enters: self.enters(&ran),
            failed: None,
            wrong: Vec::new(),
        };
        if let Ended::Undecided = ran.ended {
            return look;
        }
        let lir = self.at.lir;
        let mut vars = BTreeMap::new();
        let types = self.decl.params(lir).iter().map(|p| &p.ty).zip(&start.args).zip(&self.inputs.args);
        let states = lir.states.iter().map(|s| &s.ty).zip(&start.world).zip(&self.inputs.world);
        for ((ty, v), &var) in types.chain(states) {
            if let Some(v) = self.untyped(v, ty) {
                vars.insert(var, v);
            }
        }
        let result = match self.decl {
            Decl::Fn(f) => &lir.func(f).result,
            Decl::Rule(r) => &lir.rule(r).result,
        };
        let gave = match &ran.ended {
            Ended::Gives(v) => self.untyped(v, result),
            Ended::Fails(f) => self.untyped(&Value::Failure(f.clone()), &LTy::Failure),
            _ => None,
        };
        let world: Vec<Option<Val>> = lir.states.iter().zip(&ran.world).map(|(s, v)| self.untyped(v, &s.ty)).collect();
        if let Ended::Fails(f) = &ran.ended {
            look.failed = Some(f.name.clone());
        }
        let log = std::mem::take(&mut self.enc.log);
        let mut model = Model::new(self.enc, self.at, vars, self.looks);
        // Whether the run was stopped before here, by what somebody else answers for.
        let mut over = false;
        for (n, entry) in log.iter().enumerate() {
            match entry {
                Entry::Fact { term, since, owed, .. } => {
                    let Some(truth) = model.truth(*term) else { continue };
                    look.facts.insert(n, truth);
                    over |= !truth && matches!((owed, &ran.ended), (Some(o), Ended::Stops(d)) if ends_so(&o.end, d));
                    // What a run that was stopped did not come to may be false.
                    if !truth && (look.ended || *since != Since::Here) {
                        look.wrong.push(format!("fact {n} is false: {}", model.show(*term)));
                    }
                }
                Entry::Claim(_) if over => _ = look.claims.insert(n, (false, Bears::Not)),
                Entry::Claim(c) => {
                    let (path, goal) = (model.truth(c.path), model.truth(c.goal));
                    let ends = match (&c.end, &ran.ended) {
                        (End::Stop { .. }, Ended::Stops(d)) => ends_so(&c.end, d),
                        (End::Fail(name), Ended::Fails(f)) => f.name == *name && f.data.is_empty(),
                        _ => false,
                    };
                    let bears = match (path, goal) {
                        (Some(false), _) | (_, Some(true)) => Bears::Not,
                        (Some(true), Some(false)) if ends => Bears::Breaks,
                        (Some(true), Some(false)) => {
                            if look.ended && (c.kind.promised() || matches!(c.end, End::Fail(_))) {
                                look.wrong.push(format!(
                                    "the run gets past {}, which is false: {}",
                                    c.key,
                                    model.show(c.goal)
                                ));
                            }
                            Bears::Not
                        }
                        _ if ends => Bears::Maybe,
                        _ => Bears::Not,
                    };
                    // What a run was stopped before it did not come to. That an arm takes the value is asked of every
                    // run that gets past the `match`; and what the terms do not say of a member, the evaluator does.
                    let past = ran.past.contains(&(c.span.file.0, c.span.lo, c.span.hi));
                    let came = match path {
                        _ if c.goal == Terms::FALSE => past,
                        Some(path) => path,
                        None => past,
                    };
                    look.claims.insert(n, (look.ended && came || bears == Bears::Breaks, bears));
                }
            }
        }
        if let Some(o) = self.outcome {
            same(&mut model, o, &ran.ended, gave, &world, (self.at.lir.has_labels(), &mut look.wrong));
        }
        self.looks = model.looks;
        self.enc.log = log;
        if self.looks == 0 {
            // What was not worked out to the end shows nothing.
            return Look::default();
        }
        if let Ended::Stops(d) = ran.ended {
            let explained = look.claims.values().any(|(_, b)| *b != Bears::Not) || self.enc.hidden > 0;
            look.stopped = Some(*d);
            if !explained && !self.others_end_so(&look) {
                let d = look.stopped.as_ref().map(|d| format!("{} {}", d.code, d.message)).unwrap_or_default();
                look.wrong.push(format!("no claim says that a run stops here: {d}"));
            }
        }
        look
    }

    fn untyped(&mut self, v: &Value<'l>, t: &LTy) -> Option<Val> {
        val(&mut self.enc.sorts, &mut self.enc.terms, v, t).ok()?
    }
}

/// Whether a run that breaks a claim with this end is stopped like that.
pub fn ends_so(end: &End, d: &Diag) -> bool {
    matches!(end, End::Stop { code, span, says } if d.code == *code && d.span == Some(*span) && d.message.starts_with(says.as_str()))
}

/// Every fact is true of a run that ended.
pub(crate) fn truth_of_facts(
    model: &mut Model<'_, '_>,
    log: &[Entry],
    but: &[std::ops::Range<usize>],
    wrong: &mut Vec<String>,
) {
    for (n, entry) in log.iter().enumerate() {
        if let Entry::Fact { term, .. } = entry
            && !but.iter().any(|entries| entries.contains(&n))
            && model.truth(*term) == Some(false)
        {
            wrong.push(format!("fact {n} is false: {}", model.show(*term)));
        }
    }
}

/// Holds how a run ended against what the terms say. With `hides` what is wrong says no value: one may have a label.
pub(crate) fn same(
    model: &mut Model<'_, '_>,
    o: &Outcome,
    ended: &Ended<'_>,
    gave: Option<Val>,
    world: &[Option<Val>],
    (hides, wrong): (bool, &mut Vec<String>),
) {
    let (gives, of) = match ended {
        Ended::Gives(_) => (true, o.value),
        Ended::Fails(_) => (false, o.failure),
        Ended::Stops(_) | Ended::Undecided => return,
    };
    if model.truth(o.gives) == Some(!gives) {
        wrong.push(format!("the run {}, the terms say it does not", if gives { "gives a value" } else { "fails" }));
        return;
    }
    let mut hold = |what: &str, term: Option<TermId>, run: Option<Val>| {
        if let (Some(term), Some(run)) = (term, run)
            && let Some(v) = model.value(term)
            && v != run
        {
            let term = model.show(term);
            wrong.push(if hides {
                format!("{what} is not the same in the run and in the terms: {term}")
            } else {
                format!("{what} is {run:?} in the run and {v:?} in the terms: {term}")
            });
        }
    };
    hold(if gives { "the value" } else { "the failure" }, of, gave);
    if gives {
        for (&t, v) in o.world.iter().zip(world) {
            hold("a state", Some(t), v.clone());
        }
    }
}
