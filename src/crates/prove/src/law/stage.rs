//! One place where laws are asked: its terms, what is known there, and a question to the search for each law.

use super::Break;
use super::aside::at;
use super::trial::{Trial, Written};
use crate::audit::{Branches, Past, Stopped, untested};
use crate::encode::law::{HIDES, Place, Said};
use crate::encode::{Encoder, Entry, Gone, NotSeen, Since, Stated};
use crate::run::{LOOKS, Options, SHARE};
use crate::solve::{self, Case, Found, Stop, Why, solve};
use crate::term::Terms;
use spec_lang_ir::{LawId, Mentions, Program, RuleId};
use spec_lang_lir::Lir;
use spec_lang_lir::eval::Machine;
use spec_lang_lir::facts::Facts;
use spec_lang_proof::TermId;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

/// A place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    /// The world the program starts with.
    Start,
    /// Any world.
    World,
    /// Any world, and whether the law says anything there: where one that is to rule a start out fails, it does not.
    Answers,
    /// Any step of this rule from any world: before it the laws that are known, behind it the one that is asked about.
    Step(RuleId),
    /// No world: a law over values.
    Values,
}

/// Whether `law` holds at a place where `under` hold before.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Asked {
    pub law: LawId,
    pub under: BTreeSet<LawId>,
}

#[derive(Clone, Debug)]
pub struct Proof {
    /// Steps of its certificates.
    pub steps: usize,
    /// The laws it used.
    pub leans: BTreeSet<LawId>,
    /// The entries of the log that it used, and the places of those that no run was held against.
    uses: BTreeSet<usize>,
    pub(super) untested: BTreeSet<Past>,
}

#[derive(Clone, Debug)]
pub struct Answer {
    pub under: BTreeSet<LawId>,
    /// The error is what was missing.
    pub proof: Result<Proof, String>,
    /// How a step ends for which it is open.
    pub open_ways: Vec<String>,
    /// The search ran out: with less to go through it may find what it did not find.
    pub ran_out: bool,
    /// What helps, where a piece that nobody looks into is in the way.
    pub unseen: Option<&'static str>,
    /// Why the kernel did not take what the search found.
    pub refused: Vec<String>,
    /// Cases that nothing known rules out: a run from there may break the law.
    pub cases: Vec<Case>,
}

/// What the runs at a place showed.
#[derive(Clone, Debug, Default)]
pub struct Looked {
    pub laws: BTreeMap<LawId, LawSeen>,
    /// Differences between a run and the terms.
    pub wrong: Vec<String>,
    /// The facts that some run was held against, by their place in the log of the stage.
    pub(super) tried: BTreeSet<usize>,
    /// The runs of each rule that a promise stopped, one for each promise.
    pub stopped: BTreeMap<RuleId, Vec<Stopped>>,
}

/// What they showed of one law.
#[derive(Clone, Debug, Default)]
pub struct LawSeen {
    /// Runs from an allowed world on which it held.
    pub held: u32,
    pub broken: Option<Break>,
    /// Through what it says.
    pub branches: Branches,
}

impl Looked {
    pub fn add(&mut self, later: Looked) {
        for (l, seen) in later.laws {
            let own = self.laws.entry(l).or_default();
            own.held = own.held.max(seen.held);
            own.branches.add(&seen.branches);
            own.broken = own.broken.take().or(seen.broken);
        }
        self.wrong.extend(later.wrong);
        for (r, stopped) in later.stopped {
            self.stopped.entry(r).or_default().extend(stopped);
        }
    }
}

/// Looks at one place.
#[derive(Clone, Copy, Debug)]
pub struct Look<'l> {
    pub prog: &'l Program,
    pub lir: &'l Lir,
    pub facts: &'l Facts,
    pub stage: Stage,
    /// What the draws of a step lean on.
    pub mentions: Option<&'l Mentions>,
    pub options: Options,
}

/// The terms of a place.
pub(super) struct Room<'l> {
    pub enc: Encoder<'l>,
    pub place: Place,
    /// What the laws say of the world before.
    pub before: BTreeMap<LawId, Before>,
    /// What they say where they are asked.
    pub here: BTreeMap<LawId, Said>,
    /// Which entries of the log came with the terms of which law, and why. The others are of the place.
    came: Vec<(Range<usize>, LawId, Came)>,
    /// Of each law that is asked the ways through what it says, by their places in the encoder's.
    pub ways: BTreeMap<LawId, Range<usize>>,
    /// The first piece of the place that nobody looks into.
    hidden: Option<NotSeen>,
    /// What was stated of the place. The terms of each law go on from there, so its entries are all it needs.
    stated: Stated,
}

/// Why the terms of a law are there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Came {
    /// It is asked, of one value of each of its other parameters. What is known of those is known in its own question
    /// alone: a type may have no value.
    Asked,
    /// It is known of the world before, whatever its other parameters are.
    Known,
}

impl Room<'_> {
    /// The entries of the log that say nothing where `l` is asked and those of `under` are known.
    pub(super) fn of_others(&self, l: LawId, under: &dyn Fn(LawId) -> bool) -> Vec<Range<usize>> {
        let is_other = |k: LawId, why: Came| if why == Came::Asked { k != l } else { !under(k) };
        self.came.iter().filter(|(_, k, why)| is_other(*k, *why)).map(|(entries, ..)| entries.clone()).collect()
    }
}

/// A law of the world before.
pub(super) struct Before {
    /// Of any values of its other parameters.
    pub said: Said,
    /// It holds of all of them.
    pub all: TermId,
    /// It is false of none: the world is one that a trace may start from, as far as this law goes.
    pub allows: TermId,
}

impl<'l> Look<'l> {
    pub fn at(&self, asked: &[Asked]) -> super::Known {
        let mut known = super::Known::default();
        let mut answer = |a: &Asked, answer: Answer| {
            known.answers.entry((self.stage, a.law)).or_default().push(answer);
        };
        let nothing = |a: &Asked, (why, helps): (String, &'static str)| Answer {
            under: a.under.clone(),
            proof: Err(why),
            open_ways: Vec::new(),
            ran_out: false,
            unseen: Some(helps),
            refused: Vec::new(),
            cases: Vec::new(),
        };
        let room = match (Machine::new(self.lir), Encoder::new(self.lir, self.facts, "a law")) {
            (Ok(at), Some(enc)) => self.room(enc, &at).map(|room| (at, room)),
            _ => Err(Gone::Lost { span: None, what: "a program that does not start".into() }),
        };
        let (at, mut room) = match room {
            Ok(both) => both,
            Err(gone) => {
                let (what, helps) = self.says(&gone, None);
                let why = format!("not looked into: {what}");
                asked.iter().for_each(|a| answer(a, nothing(a, (why.clone(), helps))));
                return known;
            }
        };
        let mut lost: BTreeMap<LawId, (String, &'static str)> = BTreeMap::new();
        for a in asked {
            for &l in a.under.iter().chain(&self.lir.law(a.law).starts_under) {
                if self.stage != Stage::Start && !room.before.contains_key(&l) && !lost.contains_key(&l) {
                    // What nobody can say in terms is not known, and a proof does without it.
                    if let Err(gone) = self.known_before(&mut room, l) {
                        lost.insert(l, self.says(&gone, room.enc.first_hidden.as_ref()));
                    }
                }
            }
            if !room.here.contains_key(&a.law) {
                let (log, ways) = (room.enc.log.len(), room.enc.ways.len());
                room.enc.state_again(&room.stated);
                match room.enc.said(a.law, &here(&room, self.lir, a.law), false) {
                    Ok(said) => {
                        room.came.push((log..room.enc.log.len(), a.law, Came::Asked));
                        room.ways.insert(a.law, ways..room.enc.ways.len());
                        room.here.insert(a.law, said);
                    }
                    Err(gone) => {
                        room.enc.log.truncate(log);
                        lost.insert(a.law, self.says(&gone, room.enc.first_hidden.as_ref()));
                    }
                }
            }
        }
        for a in asked {
            let given = match room.here.get(&a.law).cloned() {
                Some(here) => self.ask(&mut room, a, &here),
                None => {
                    let (what, helps) = lost.get(&a.law).cloned().unwrap_or_default();
                    nothing(a, (format!("the law is not looked into: {what}"), helps))
                }
            };
            answer(a, given);
        }
        // Without a proof: more is tried, first what the search left open.
        let mut open: BTreeMap<LawId, Vec<Case>> = BTreeMap::new();
        for ((_, l), all) in &known.answers {
            for a in all.iter().filter(|a| a.proof.is_err()) {
                open.entry(*l).or_default().extend(a.cases.iter().cloned());
            }
        }
        let laws: Vec<LawId> = asked.iter().map(|a| a.law).collect::<BTreeSet<_>>().into_iter().collect();
        let written = Written { stage: self.stage, mentions: self.mentions, options: self.options };
        let looked = Trial::new(&mut room, &at, written).run(&laws, &open);
        for a in known.answers.values_mut().flatten() {
            if let Ok(proof) = &mut a.proof {
                proof.untested = untested(&room.enc.log, proof.uses.iter().copied(), &looked.tried);
            }
        }
        known.looked.insert(self.stage, looked);
        known
    }

    fn room(&self, mut enc: Encoder<'l>, at: &Machine<'l>) -> Result<Room<'l>, Gone> {
        let place = match self.stage {
            Stage::Start => Place::World(enc.world_of(&at.world)?),
            Stage::World | Stage::Answers => Place::World(enc.any_world()?),
            Stage::Step(r) => Place::Step(Box::new(enc.step(r)?)),
            Stage::Values => Place::Nowhere,
        };
        let stated = enc.stated();
        let hidden = enc.first_hidden.take();
        Ok(Room {
            enc,
            hidden,
            place,
            before: BTreeMap::new(),
            here: BTreeMap::new(),
            came: Vec::new(),
            ways: BTreeMap::new(),
            stated,
        })
    }

    /// What there are no terms for, with its place, and what helps. Of a law that calls what may be stopped it is the
    /// first piece that nobody follows, `hidden`.
    fn says(&self, gone: &Gone, hidden: Option<&NotSeen>) -> (String, &'static str) {
        let piece = match (gone, hidden) {
            (Gone::Lost { what, .. }, Some(piece)) if what == HIDES => piece.clone(),
            (Gone::Lost { span, what }, _) => NotSeen { span: *span, what: what.clone() },
            (Gone::Fault(f), _) => NotSeen { span: None, what: format!("a term that could not be made: {f}") },
        };
        (self.stands(&piece), piece.helps())
    }

    fn stands(&self, piece: &NotSeen) -> String {
        piece.span.map_or(piece.says(), |span| at(self.prog, &piece.says(), span))
    }

    /// The place where the laws that are known are known.
    fn known_before(&self, room: &mut Room<'l>, l: LawId) -> Result<(), Gone> {
        let world = match &room.place {
            Place::World(w) => w.clone(),
            Place::Step(s) => s.before(),
            Place::Nowhere => return Ok(()),
        };
        let log = room.enc.log.len();
        room.enc.state_again(&room.stated);
        let made = room.enc.said(l, &Place::World(world), true).and_then(|said| {
            let holds = room.enc.terms.implies(said.typed, said.holds)?;
            let all = room.enc.for_every(&said.others, holds)?;
            let fails = room.enc.terms.not(said.answers)?;
            let not_false = room.enc.terms.or(&[holds, fails])?;
            let allows = room.enc.for_every(&said.others, not_false)?;
            Ok(Before { said, all, allows })
        });
        match made {
            Ok(before) => {
                room.came.push((log..room.enc.log.len(), l, Came::Known));
                room.before.insert(l, before);
                Ok(())
            }
            Err(gone) => {
                room.enc.log.truncate(log);
                Err(gone)
            }
        }
    }

    fn ask(&self, room: &mut Room<'l>, a: &Asked, here: &Said) -> Answer {
        // What is known: first the laws, then what the terms are.
        let mut known: Vec<TermId> = Vec::new();
        let mut laws: Vec<LawId> = Vec::new();
        for l in &a.under {
            if let Some(before) = room.before.get(l) {
                known.push(before.all);
                laws.push(*l);
            }
        }
        // Not what came with other laws that were asked here: no answer depends on what else is asked, and the search has
        // less to go through.
        let others = room.of_others(a.law, &|k| a.under.contains(&k));
        let mut entries: Vec<usize> = Vec::new();
        for (n, entry) in room.enc.log.iter().enumerate() {
            if let Entry::Fact { term, since, .. } = entry
                && !others.iter().any(|entries| entries.contains(&n))
                && *since != Since::Machine
                && *term != Terms::TRUE
                && !known.contains(term)
            {
                known.push(*term);
                entries.push(n);
            }
        }
        let first = known.len() - entries.len();
        let mut answer = Answer {
            under: a.under.clone(),
            proof: Ok(Proof { steps: 0, leans: BTreeSet::new(), uses: BTreeSet::new(), untested: BTreeSet::new() }),
            open_ways: Vec::new(),
            ran_out: false,
            unseen: room.hidden.as_ref().map(NotSeen::helps),
            refused: Vec::new(),
            cases: Vec::new(),
        };
        let mut looks = u64::from(self.options.steps) * LOOKS / SHARE;
        let mut ask = |room: &mut Room<'l>, answer: &mut Answer, goal: TermId| -> Option<Why> {
            if goal == Terms::TRUE {
                return None;
            }
            let asked = solve::Asked { bank: &room.enc.terms.bank, known: &known, goal };
            match solve(&asked, self.options.steps, &mut looks) {
                Found::Proved { known: used, steps, .. } => {
                    if let Ok(proof) = &mut answer.proof {
                        proof.steps += steps;
                        proof.leans.extend(used.iter().filter_map(|&n| laws.get(n).copied()));
                        proof.uses.extend(used.iter().filter_map(|&n| entries.get(n.checked_sub(first)?).copied()));
                    }
                    None
                }
                Found::Open(Stop { why, case }) => {
                    if !case.is_empty() && !answer.cases.contains(&case) {
                        answer.cases.push(case);
                    }
                    Some(why)
                }
            }
        };
        let goal = if self.stage == Stage::Answers { here.answers } else { here.holds };
        if ask(room, &mut answer, goal).is_none() {
            return answer;
        }
        // The same again in pieces: each way the step ends, and each thing the law says. One that stays open says where.
        let ways = match &room.place {
            Place::Step(s) => s.ways.clone(),
            Place::World(_) | Place::Nowhere => vec![(String::new(), Terms::TRUE)],
        };
        let mut why = None;
        for (name, when) in ways {
            for part in room.enc.terms.conjuncts(goal) {
                let Ok(goal) = room.enc.terms.implies(when, part) else { continue };
                if let Some(open) = ask(room, &mut answer, goal) {
                    answer.ran_out |= matches!(open, Why::Steps | Why::Looks);
                    if let Why::Refused(f) = &open {
                        answer.refused.push(f.to_string());
                    }
                    if !name.is_empty() && !answer.open_ways.contains(&name) {
                        answer.open_ways.push(name.clone());
                    }
                    why = why.or(Some((open, goal)));
                }
            }
        }
        if let Some((why, goal)) = why {
            let more = match (&why, &room.hidden) {
                (Why::Steps | Why::Looks, _) => self.options.hint(),
                (Why::Stuck, Some(piece)) => format!(", and nobody looks into {}", self.stands(piece)),
                (Why::Stuck | Why::Large | Why::Refused(_), _) => String::new(),
            };
            answer.proof = Err(crate::run::missing(&room.enc, &[goal], why) + &more);
        }
        answer
    }
}

/// Where a law is asked: one that says where traces start in the world behind the step, any other of the step.
pub(super) fn here(room: &Room<'_>, lir: &Lir, l: LawId) -> Place {
    match &room.place {
        Place::Step(s) if starts_traces(lir, l) => Place::World(s.after()),
        place => place.clone(),
    }
}

/// Whether the law is over states, and rules out the starts of its own traces where it is false.
pub(super) fn starts_traces(lir: &Lir, l: LawId) -> bool {
    lir.law(l).starts_under.contains(&l)
}
