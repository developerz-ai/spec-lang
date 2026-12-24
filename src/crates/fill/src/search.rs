//! The order in which bodies are looked at, and when to stop. The bank grows by one weight at a time; what it has is held
//! against the examples, put together where one term is not enough, and what is right for all of them goes to the judge.

use crate::bank::{Bank, Shared, TermNo};
use crate::examples::{Examples, Want};
use crate::hole::Hole;
use crate::judge::Judge;
use crate::plan::Writer;
use crate::scratch::Scratch;
use crate::split::{Plan, Set, Split, Weighed};
use crate::values::{No, STOPS, Values};
use spec_lang_engine::Value;
use spec_lang_engine::fill::Fills;
use spec_lang_ir::Program;
use spec_lang_testing::{Check, Config, Stops};
use spec_lang_types::{Checked, Type};
use std::collections::BTreeSet;
use std::sync::Arc;

/// How far a search goes. It counts and does not measure time, so the answer is the same on every machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Budget {
    /// Evaluation steps, those of the checks too.
    pub steps: u64,
    /// Bodies that pass, after which nothing more is looked for.
    pub bodies: usize,
}

/// A body that passes, as far as the search has asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Body {
    pub text: String,
    /// How many names, numbers and operations it is made of; one that only an example has counts three.
    pub weight: u16,
    /// A number, a text or a name in it stands nowhere but in an example.
    pub special: bool,
}

/// Why no more was looked at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    /// There are as many as were asked for, or one, and as much again has been spent on others.
    Enough,
    /// The steps were spent.
    Budget,
    /// So many bodies passed the short checks and not the others that a row more would say more than going on.
    Refused,
    /// There is no other body: of a type with three values somebody has soon seen all.
    Closed,
}

/// The body that came nearest, where none passes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Missed {
    pub body: Body,
    /// Of the short checks that come to the hole, how many it passes.
    pub passes: usize,
    pub of: usize,
    /// The first it fails, by its name.
    pub fails: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// The lightest first.
    pub bodies: Vec<Body>,
    pub ended: Ended,
    /// Every term of the hole's type up to this weight was looked at.
    pub whole: u16,
    /// Terms that give something else than every lighter one.
    pub terms: usize,
    pub steps: u64,
    /// The checks that come to the hole, as far as was seen before anything stood there.
    pub reached: Vec<String>,
    /// The checks that lean on the declaration with the hole.
    pub leaning: Vec<String>,
    pub nearest: Option<Missed>,
    /// How many others pass and answer like one of the bodies.
    pub alike: usize,
    /// Those that were not taken, and which check refused each.
    pub refused: Vec<(Body, String)>,
}

/// What whoever asks all there is to ask makes of a body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Taken {
    New,
    /// It answers like one that was taken.
    Alike,
    /// It cannot stand there: it may fail, and the declaration does not say so.
    Wrong,
    /// By this check.
    Refused(String),
}

pub type Takes<'t> = dyn FnMut(&Body) -> Taken + 't;

/// Terms of the hole's type for which all short checks run, where only a run says whether one is right.
const JUDGED: usize = 2_000;
/// Terms that are kept: what they hold in memory grows with them.
const TERMS: usize = 400_000;
/// What is spent on others once one is found, at least.
const AGAIN: u64 = 300_000;

/// Steps for which a body that is put together waits for a lighter one, on top of what was spent until it was found.
const PATIENCE: u64 = 500_000;
/// After so many bodies that were not taken no other is looked for.
const REFUSED: usize = 8;
/// So often all is asked again with more examples, and so many come from the runs of refused bodies each time.
const ROUNDS: u32 = 3;
const FURTHER: usize = 8;
/// What was looked at is looked at again then, so it happens only until this part of the budget is spent.
const EARLY: u64 = 8;
/// Nor after so many that are nothing new or cannot stand there.
const ASIDE: usize = 24;
/// What gives the one answer of the examples whatever it is given has learnt it by heart, and comes behind what reads
/// something.
const BY_HEART: u16 = 20;
/// Another body may weigh so much more than the first: what is much longer says nothing about what is meant.
const BEYOND: u16 = 3;

/// Look for bodies for the hole of `scratch`, in `program`, which has the text of it. `None` when it has no such hole.
/// What `takes` refuses is no body: it is asked of each that passes here, where a check has a part of its samples and no
/// long run. The search ends early when `stops` says that nobody wants the answer any more. It runs programs, so whoever
/// calls it has the stack for that ([`spec_lang_world::stack`]).
pub fn search(
    program: &Checked,
    scratch: &Scratch,
    config: Config,
    budget: Budget,
    stops: Stops<'_>,
    takes: &mut Takes<'_>,
) -> Option<Found> {
    let config = Config { jobs: 1, digests: false, verdict_only: true, ..config };
    let (hole, ready) = scratch.read(program)?;
    let p = &program.prog;
    let fills = Arc::new(Fills::default());
    let mut examples = Examples::of(program, &hole, config, budget.steps, &fills)?;
    let mut judge = Judge::new(program, (config, budget.steps), hole.at, fills.clone(), &examples.leaning);
    let names = |checks: &[Check]| checks.iter().map(|c| c.name(p)).collect::<Vec<_>>();
    let mut found = Found {
        bodies: Vec::new(),
        ended: Ended::Budget,
        whole: 0,
        terms: 0,
        steps: 0,
        reached: names(&examples.reached),
        leaning: names(&examples.leaning),
        nearest: None,
        alike: 0,
        refused: Vec::new(),
    };
    if examples.all.is_empty() {
        return Some(found);
    }
    let (mut tried, mut near, mut before) = (BTreeSet::new(), None, 0);
    for round in 0..=ROUNDS {
        let interps = examples.interps.iter().map(|it| it.aside()).collect();
        let shared = Shared::new(&ready, scratch.ops.types.len(), scratch.item(), interps, fills.clone());
        let bank = Bank::new(&shared, examples.all.clone(), None);
        let wants: Vec<Wanted> =
            examples.wants.iter().map(|w| Wanted::of(w, &mut shared.values.borrow_mut())).collect();
        let known = wants.iter().map(|w| if let Wanted::Is(n) = w { *n } else { STOPS }).collect();
        let search = Search {
            p,
            scratch,
            hole: &hole,
            asked: &examples.asked,
            wants,
            shared: &shared,
            bank,
            split: Split::new(scratch.ops.goal, known),
            judge: &mut judge,
            judged: 0,
            nearest: None,
            before,
            tried: &mut tried,
            near: &mut near,
            is_last: round == ROUNDS,
        };
        match search.run(&mut found, budget, stops, takes) {
            Some(steps) => before = steps,
            None => break,
        }
        // Terms that were the same wherever a run came to the hole differ there, and were one term until now.
        for there in judge.further().into_iter().take(FURTHER) {
            examples.add(examples.base.standing(&there), there.env);
        }
    }
    Some(found)
}

/// What the hole itself has to give in an example.
#[derive(Clone, Debug)]
enum Wanted {
    Is(No),
    Fails(String, Vec<Value>),
}

impl Wanted {
    fn of(want: &Want, values: &mut Values) -> Wanted {
        match want {
            Want::Gives(v) => Wanted::Is(values.number(v.clone())),
            Want::Fails(name, data) => Wanted::Fails(name.clone(), data.clone()),
        }
    }

    fn is(&self, n: No, values: &Values) -> bool {
        match self {
            Wanted::Is(wanted) => *wanted == n,
            Wanted::Fails(name, data) => matches!(
                values.get(n),
                Some(Value::Failure(f)) if f.name == *name && (data.is_empty() || f.data == *data)
            ),
        }
    }
}

struct Search<'x, 's, 'a, 'p> {
    p: &'p Program,
    scratch: &'x Scratch,
    hole: &'x Hole,
    asked: &'x [Check],
    /// What it has to give in each of them; empty where only a run tells.
    wants: Vec<Wanted>,
    shared: &'s Shared<'a, 'p>,
    bank: Bank<'s, 'a, 'p>,
    split: Split,
    judge: &'x mut Judge<'p>,
    judged: usize,
    /// How many examples the term is right for that is right for the most.
    nearest: Option<(usize, u16, TermNo)>,
    /// The steps of the rounds before, without those of the judge.
    before: u64,
    /// The bodies that were held against the checks.
    tried: &'x mut BTreeSet<String>,
    /// The first that was right in every example, and that another check refused.
    near: &'x mut Option<Missed>,
    is_last: bool,
}

impl<'s, 'a, 'p> Search<'_, 's, 'a, 'p> {
    /// The steps that were spent, when a run was brought further by a body that is refused and nothing was found yet: then
    /// all is asked again with what is there.
    fn run(mut self, found: &mut Found, budget: Budget, stops: Stops<'_>, takes: &mut Takes<'_>) -> Option<u64> {
        let mut offered: BTreeSet<String> = BTreeSet::new();
        // What is right in every example and weighs more than what was looked at: something lighter may come yet.
        let mut waiting: Vec<(Weighed, Body)> = Vec::new();
        let (mut patience, mut wrong) = (None, 0);
        let mut most = budget.steps;
        loop {
            let left = most.saturating_sub(self.spent());
            let is_over = left == 0 || stops() || self.bank.terms.len() >= TERMS;
            let is_closed = self.bank.is_closed();
            let is_whole = !is_over && !is_closed && self.bank.grow(self.bank.spent + left);
            let weight = self.bank.whole + u16::from(!is_whole);
            if !is_over && !is_closed {
                for w in self.look(weight, most.saturating_sub(self.spent())) {
                    let body = self.writer().written(&w);
                    if !self.tried.contains(&body.text) && offered.insert(body.text.clone()) {
                        waiting.push((w, body));
                    }
                }
                waiting.sort_by_key(|(w, _)| w.weight);
            }
            if !waiting.is_empty() {
                patience.get_or_insert(self.spent() * 4 + PATIENCE);
            }
            let is_due = !is_whole || patience.is_some_and(|p| self.spent() >= p);
            while let Some((w, _)) = waiting.first().filter(|_| !stops()) {
                let is_near = found.bodies.first().is_none_or(|first: &Body| w.weight <= first.weight + BEYOND);
                let is_full = found.bodies.len() >= budget.bodies || self.spent() >= budget.steps;
                if !is_near || is_full || !(is_due || w.weight <= weight) {
                    break;
                }
                let (w, body) = waiting.remove(0);
                let Some(whole) = self.writer().whole(&w.plan) else { continue };
                self.tried.insert(body.text.clone());
                if let Some(check) = self.judge.refuses(&whole) {
                    let (n, fails) = (self.asked.len(), Some(check.name(self.p)));
                    self.near.get_or_insert(Missed { body, passes: n, of: n, fails });
                    continue;
                }
                match takes(&body) {
                    Taken::New => {
                        found.bodies.push(body);
                        if found.bodies.len() == 1 {
                            // The others say what else it could be, which is worth as much again.
                            most = most.min((2 * self.spent()).max(AGAIN));
                        }
                    }
                    Taken::Alike => found.alike += 1,
                    Taken::Wrong => wrong += 1,
                    Taken::Refused(check) => found.refused.push((body, check)),
                }
                if found.refused.len() >= REFUSED || found.alike + wrong >= ASIDE {
                    break;
                }
            }
            let is_early = !self.is_last && self.spent() < budget.steps / EARLY;
            if is_early && is_whole && found.bodies.is_empty() && self.judge.is_further() {
                return Some(self.before + self.bank.spent + self.split.spent);
            }
            let is_enough = found.bodies.len() >= budget.bodies || found.alike + wrong >= ASIDE;
            if !is_whole || is_enough || found.refused.len() >= REFUSED {
                break;
            }
        }
        found.ended = match found.bodies.is_empty() {
            _ if self.bank.is_closed() => Ended::Closed,
            true if found.refused.len() >= REFUSED => Ended::Refused,
            true => Ended::Budget,
            false => Ended::Enough,
        };
        (found.whole, found.terms, found.steps) = (self.bank.whole, self.bank.terms.len(), self.spent());
        if found.bodies.is_empty() {
            found.nearest = self.near.take().or_else(|| self.missed());
        }
        None
    }

    fn spent(&self) -> u64 {
        self.before + self.bank.spent + self.split.spent + self.judge.steps()
    }

    fn writer(&self) -> Writer<'_, 's, 'a, 'p> {
        Writer { p: self.p, hole: self.hole, ops: &self.scratch.ops, bank: &self.bank }
    }

    /// What is right in all examples, among the terms that weigh so much and what they can be put together to.
    fn look(&mut self, weight: u16, most: u64) -> Vec<Weighed> {
        let ops = &self.scratch.ops;
        let bool = ops.number(&Type::Bool);
        let all: Set = if self.asked.is_empty() { 0 } else { Set::MAX >> (64 - self.asked.len()) };
        let mut right = Vec::new();
        for t in self.bank.weighing(ops.goal, weight).to_vec() {
            let set = self.right(t);
            let count = set.count_ones() as usize;
            if self.nearest.is_none_or(|(most, ..)| count > most) {
                self.nearest = Some((count, weight, t));
            }
            if set == all {
                let term = self.bank.term(t);
                let weight = if term.special && !term.reads { weight + BY_HEART } else { weight };
                right.push(Weighed { weight, plan: Plan::Term(t) });
            }
            self.split.is_right_for(set, weight, t);
        }
        self.split.learn(&self.bank, bool, weight, self.asked.len());
        if all != 0 {
            right.extend(self.split.solve(&mut self.bank, all, most));
        }
        right
    }

    /// For which of the examples `t` is right.
    fn right(&mut self, t: TermNo) -> Set {
        if !self.wants.is_empty() {
            let values = self.shared.values.borrow();
            let row = self.wants.iter().zip(self.bank.row(t)).enumerate();
            let is_right = row.filter(|(_, (want, n))| want.is(**n, &values));
            return is_right.fold(0, |set, (e, _)| set | 1 << e);
        }
        if self.judged >= JUDGED {
            return 0;
        }
        self.judged += 1;
        let Some(whole) = self.writer().whole(&Plan::Term(t)) else { return 0 };
        self.judge.put(Some(&whole));
        (0..self.asked.len()).filter(|e| self.judge.passes(self.asked[*e])).fold(0, |set, e| set | 1 << e)
    }

    fn missed(&mut self) -> Option<Missed> {
        let (passes, weight, t) = self.nearest?;
        let set = self.right(t);
        let first = (0..self.asked.len()).find(|e| set & (1 << e) == 0);
        Some(Missed {
            body: self.writer().written(&Weighed { weight, plan: Plan::Term(t) }),
            passes,
            of: self.asked.len(),
            fails: first.map(|e| self.asked[e].name(self.p)),
        })
    }
}
