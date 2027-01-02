//! The part no certificate covers: whether the terms say what the program does.
//!
//! Drawn runs of the evaluator, each held against the terms at the same start: how the run ended is what the terms say,
//! its value, its failure and its world are theirs, every fact is true, and a run that was stopped was stopped by a claim
//! the terms call false there. A difference is a defect of this toolchain (`E-PROVE-AUDIT`), and nothing of the
//! declaration is proven then. The same runs try to break each claim, whoever says that it is proven.

use crate::claim::{Claim, End};
use crate::copies;
use crate::draw::{self, Decl, Ended, Ran, Start};
use crate::encode::{Encoder, Entry, Inputs, Outcome, Since, To, Way};
use crate::fill::Filler;
use crate::model::Model;
use crate::run::Options;
use crate::solve::{Asked, Case, Part, Reach, reach};
use crate::term::Terms;
use crate::value::{Val, val};
use spec_lang_diag::Diag;
use spec_lang_ir::Mentions;
use spec_lang_lir::eval::value::Value;
use spec_lang_lir::eval::{Around, Call, Draw, Machine};
use spec_lang_lir::{LTy, Lir, StateRole};
use spec_lang_proof::{Op, Term, TermId};
use spec_lang_syntax::{FileId, Span};
use spec_lang_world::{Rng, seed_for};
use std::collections::{BTreeMap, BTreeSet};

/// Runs from what the search leaves open at one place, each with other draws of the rest.
pub(crate) const TRIES: u32 = 4;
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
    /// Facts that no run was held against: they speak of a round of a loop, or of a value that is any.
    pub untried: u32,
    /// Differences between a run and the terms: none, or nothing here is proven.
    pub wrong: Vec<String>,
    /// Of each run that was stopped by a claim, and the terms do not say by which: the ones it may be, by their places in
    /// the log. They are not all true.
    pub one_of: BTreeSet<Vec<usize>>,
    /// The runs that a promise of another declaration stopped, one for each promise.
    pub stopped: Vec<Stopped>,
    /// A piece of it is not followed step by step, as a call of a function that somebody hands on.
    pub hides: bool,
    /// The facts that some run was held against, by their place in the log.
    pub(crate) tried: BTreeSet<usize>,
    /// Where an `@access` may refuse a write: the kernel accepted no proof that it never does.
    pub refuses: Vec<Span>,
    pub branches: Branches,
}

/// A run that came to an end at a promise that somebody else keeps, or to a failure there, handled or not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stopped {
    /// Of the message, or the error.
    pub code: String,
    pub at: Span,
    pub says: String,
    pub call: String,
}

impl Stopped {
    /// Notes how a run was stopped, and what failed on its way, once for each place and what is said there.
    pub(crate) fn note(
        all: &mut Vec<Stopped>,
        lir: &Lir,
        by: Option<&Diag>,
        fell: &BTreeSet<(Past, String)>,
        call: impl Fn() -> String,
    ) {
        if let Some((d, at)) = by.and_then(|d| Some((d, d.span?))) {
            // Behind it stands the value, which may be another each time.
            let says = copies::plain(lir, &d.message);
            let what = |says: &str| says.split(": ").next().map(str::to_string);
            if !all.iter().any(|s| (&*s.code, s.at, what(&s.says)) == (d.code, at, what(&says))) {
                all.push(Stopped { code: d.code.to_string(), at, says, call: call() });
            }
        }
        for ((file, lo, hi), error) in fell {
            let at = Span::new(FileId(*file), *lo, *hi);
            if !all.iter().any(|s| (&s.code, s.at) == (error, at)) {
                all.push(Stopped { code: error.clone(), at, says: String::new(), call: call() });
            }
        }
    }
}

/// The branches of what was looked at, each a place in the text and a side there, and what the runs showed of it: in one of
/// the calls that the text is unfolded for. Not those that the kernel accepted no run comes to.
#[derive(Clone, Debug, Default)]
pub struct Branches(BTreeMap<(Past, Side), Came>);

/// Whether a run came to a branch. What it is in one call of the text, or at one member, is said of the branch: the most.
/// A call that no run came near says nothing of one of which nobody can tell.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Came {
    Never,
    /// Of some run nobody knows whether it was there: not the terms, and it has no text of its own that the evaluator would
    /// know of. That others were not, as one that never came near, says nothing of that run.
    Untold,
    Yes,
}

/// What the branch at a place is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Side {
    /// It begins there.
    Runs,
    /// What stands there fails, or refuses.
    Fails,
    /// What stands there could have failed or refused, and has not: what is behind it.
    Passes,
    /// What stands there is skipped, or the rest of it: an `if` without an `else`, an `and` whose left side is false.
    Skips,
}

impl Side {
    pub fn as_str(self) -> &'static str {
        match self {
            Side::Runs => "runs",
            Side::Fails => "fails",
            Side::Passes => "passes",
            Side::Skips => "skips",
        }
    }
}

impl Branches {
    pub(crate) fn of(ways: &[Way], went: &[Went]) -> Branches {
        let mut out = Branches::default();
        for (way, went) in ways.iter().zip(went).filter(|(_, went)| !went.never) {
            let side = match (way.to, way.runs) {
                (To::Failure, _) => Side::Fails,
                (To::On, _) => Side::Passes,
                (To::Branch, Some(_)) => Side::Runs,
                (To::Branch, None) => Side::Skips,
            };
            let came = match went {
                Went { gone: true, .. } => Came::Yes,
                Went { untold: true, .. } if way.text().is_none() => Came::Untold,
                Went { .. } => Came::Never,
            };
            if let Some(at) = way.runs.or(way.from) {
                out.add_one((place(at), side), came);
            }
        }
        out
    }

    fn add_one(&mut self, at: (Past, Side), came: Came) {
        let held = self.0.entry(at).or_insert(came);
        *held = (*held).max(came);
    }

    pub fn add(&mut self, others: &Branches) {
        others.0.iter().for_each(|(at, came)| self.add_one(*at, *came));
    }

    pub fn count(&self) -> usize {
        self.0.len()
    }

    /// Those that no run came to: what the terms say there was held against nothing.
    pub fn missed(&self) -> impl Iterator<Item = (Span, Side)> {
        self.that(Came::Never)
    }

    /// Those of which nobody can tell, as a side of a round of a loop, or of what is asked of a member.
    pub fn untold(&self) -> impl Iterator<Item = (Span, Side)> {
        self.that(Came::Untold)
    }

    fn that(&self, is: Came) -> impl Iterator<Item = (Span, Side)> {
        let all = self.0.iter().filter(move |(_, came)| **came == is);
        all.map(|(&((file, lo, hi), side), _)| (Span::new(FileId(file), lo, hi), side))
    }
}

/// A place as a run knows it.
pub(crate) fn place(at: Span) -> Past {
    (at.file.0, at.lo, at.hi)
}

/// By file, first and last byte.
pub(crate) type Past = (u32, u32, u32);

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
    /// The proof need not be wrong for it: the text may have run once more, in a piece that nobody looked into.
    pub unseen: bool,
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
    /// Whether a call of the declaration may call it again.
    pub comes_back: bool,
    /// Runs that took all the steps they have.
    endless: u32,
    /// What the runs showed of each way of the encoder's.
    ways: Vec<Went>,
}

/// What the runs showed of one way.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Went {
    pub gone: bool,
    /// Of some run nobody can tell whether it went there: the terms do not say, or it was stopped, before or behind it.
    pub untold: bool,
    /// The kernel accepted that no run goes there.
    pub never: bool,
}

impl Went {
    /// One more run: whether it `goes` there by the terms, whether it ended, and what had a value on it by the evaluator,
    /// which knows that of a text and not of which round or call of it.
    pub fn note(&mut self, way: &Way, goes: Option<bool>, ended: bool, had_a_value: impl Fn(Span) -> bool) {
        let may = goes != Some(false);
        self.gone |= may && way.text().is_some_and(&had_a_value) || goes == Some(true) && ended;
        self.untold |= may && way.needs.is_none_or(&had_a_value);
    }
}

/// Whether a run goes this way; `None` where the terms do not say.
pub(crate) fn goes(model: &mut Model<'_, '_>, way: &Way) -> Option<bool> {
    let mut goes = Some(true);
    for &t in &way.when {
        match model.truth(t) {
            Some(true) => {}
            Some(false) => return Some(false),
            None => goes = None,
        }
    }
    goes
}

/// What the runs of one declaration are weighed into.
#[derive(Default)]
struct Weighed<'l> {
    audit: Audit,
    seen: BTreeMap<usize, Seen<'l>>,
    /// Facts that a run was held against.
    tried: BTreeSet<usize>,
}

/// One run beside the terms.
#[derive(Default)]
struct Look {
    /// Of each claim, by its place in the log: whether the run came to it, and what it showed.
    claims: BTreeMap<usize, (bool, Bears)>,
    /// Of each fact whether it is true, where the terms say so.
    facts: BTreeMap<usize, bool>,
    /// Those of them that the run was held against.
    tried: Vec<usize>,
    /// The claim it was stopped at, where that is one that only the text of the declaration makes: whatever the terms say of
    /// it, a call broke it.
    at: Option<usize>,
    /// That may have been in a piece that nobody looked into.
    unseen: bool,
    /// How it was stopped, when it was.
    stopped: Option<Diag>,
    ended: bool,
    enters: bool,
    failed: Option<String>,
    /// What failed on the way, by its place, also where that was handled.
    fell: BTreeSet<(Past, String)>,
    wrong: Vec<String>,
}

impl Look {
    /// The claims the run bears on so.
    fn that(&self, b: Bears) -> impl Iterator<Item = usize> {
        self.claims.iter().filter(move |(_, (_, x))| *x == b).map(|(&n, _)| n)
    }
}

impl<'a, 'l> Auditor<'a, 'l> {
    pub fn new(
        enc: &'a mut Encoder<'l>,
        at: &'a Machine<'l>,
        decl: Decl,
        (inputs, outcome): (&'a Inputs, Option<&'a Outcome>),
        looks: u64,
    ) -> Self {
        let ways = vec![Went::default(); enc.ways.len()];
        Auditor { enc, at, decl, inputs, outcome, looks, comes_back: true, endless: 0, ways }
    }

    /// Drawn runs, as many as `options` say. Then one for each way that none of them went and for each of `cases`, what the
    /// search left open of a claim. Then, for the claims `proved` that no run came to, and while none got past `@pre`, the
    /// calls that the tests of the program make, `heard`, and more draws, until some run comes. The answer is by the place
    /// of a claim in the log.
    pub fn run(
        &mut self,
        (mentions, heard): (&'l Mentions, &[Call<'l>]),
        proved: &BTreeSet<usize>,
        cases: &[Case],
        options: Options,
    ) -> (Audit, BTreeMap<usize, Seen<'l>>) {
        let Options { seed, runs, .. } = options;
        let claims = self.enc.log.iter().enumerate().filter(|(_, e)| matches!(e, Entry::Claim(_)));
        let mut into = Weighed { seen: claims.map(|(n, _)| (n, Seen::default())).collect(), ..Weighed::default() };
        for n in 0..runs {
            if self.looks == 0 {
                break;
            }
            let (start, steps) = draw::start(self.at, self.decl, mentions, seed, n);
            self.looks = self.looks.saturating_sub(steps);
            let Some(start) = start else {
                into.audit.undecided += 1;
                continue;
            };
            self.weigh(start, &mut into);
        }
        self.go_everywhere((mentions, cases), options, &mut into);
        let places = |s: &Self, at: usize| match &s.enc.log[at] {
            Entry::Claim(c) => Some((at, (c.span.file.0, c.span.lo, c.span.hi))),
            Entry::Fact { .. } => None,
        };
        let mut left: BTreeMap<usize, (u32, u32, u32)> = proved.iter().filter_map(|&at| places(self, at)).collect();
        left.retain(|at, _| into.seen[at].reached == 0);
        let (at, decl) = (self.at, self.decl);
        let own = heard.iter().map(|c| Some(Start { world: c.world.clone(), args: c.args.clone() }));
        let more = (runs..runs.saturating_mul(MORE)).map(|n| draw::start(at, decl, mentions, seed, n));
        for (n, (start, steps)) in own.clone().map(|start| (start, 0)).chain(more).enumerate() {
            if n >= heard.len() && self.endless >= runs {
                break;
            }
            self.looks = self.looks.saturating_sub(steps);
            let Some(start) = start else { continue };
            let shut = into.audit.runs > 0 && into.audit.entered == 0;
            if left.is_empty() && !shut || self.looks == 0 {
                break;
            }
            let ran = self.run_from(&start);
            // One that is stopped may be stopped by such a claim, whatever its proof says.
            if ran.enters(self.at.lir, self.decl) && (shut || matches!(ran.ended, Ended::Stops(_)))
                || left.values().any(|place| ran.trail.past.contains(place))
            {
                self.weigh(start, &mut into);
                left.retain(|at, _| into.seen[at].reached == 0);
            }
        }
        let Weighed { mut audit, mut seen, tried } = into;
        let mut broken: Vec<_> = seen.iter_mut().filter(|(_, s)| s.broken.is_some()).collect();
        if !broken.is_empty() {
            for start in own.flatten() {
                let ran = self.run_from(&start);
                let ended = matches!(ran.ended, Ended::Gives(_) | Ended::Fails(_));
                for (n, s) in &mut broken {
                    s.own += usize::from(
                        ended && places(self, **n).is_some_and(|(_, place)| ran.trail.past.contains(&place)),
                    );
                }
            }
        }
        audit.tried.clone_from(&tried);
        let facts = self.enc.log.iter().enumerate().filter(|(_, e)| matches!(e, Entry::Fact { .. }));
        audit.untried = u32::try_from(facts.filter(|(n, _)| !tried.contains(n)).count()).unwrap_or(u32::MAX);
        audit.hides = self.enc.hidden > 0;
        audit.branches = Branches::of(&self.enc.ways, &self.ways);
        let refused = self.enc.ways.iter().zip(&self.ways).filter(|(way, went)| way.own && way.refuses && !went.never);
        audit.refuses = refused.filter_map(|(way, _)| way.runs).collect();
        (audit, seen)
    }

    /// One run for each case in which a claim may break, and for each way that no run went: what the search leaves open
    /// there, and the rest drawn. A term that is wrong behind a condition no draw meets differs from the first of them.
    fn go_everywhere(&mut self, (mentions, cases): (&'l Mentions, &[Case]), options: Options, into: &mut Weighed<'l>) {
        let mut n = 0;
        for case in cases {
            self.go((case, mentions), options, &mut n, into, None);
        }
        for way in 0..self.ways.len() {
            if self.ways[way].gone || self.looks == 0 || self.endless >= options.runs {
                continue;
            }
            match self.open_at(way, options.steps) {
                Reach::Never => self.ways[way].never = true,
                Reach::By(case) => self.go((&case, mentions), options, &mut n, into, Some(way)),
                Reach::Unknown => {}
            }
        }
    }

    /// What the search leaves open where a run goes this way.
    fn open_at(&mut self, way: usize, steps: u32) -> Reach {
        let Way { at, when, .. } = self.enc.ways[way].clone();
        let made = self.enc.known_at(at, false).and_then(|known| {
            let goes = self.enc.terms.and(&when)?;
            Ok((known.into_iter().map(|(t, _)| t).collect::<Vec<_>>(), self.enc.terms.not(goes)?))
        });
        let Ok((known, goal)) = made else { return Reach::Unknown };
        reach(&Asked { bank: &self.enc.terms.bank, known: &known, goal }, steps, &mut self.looks)
    }

    /// Runs from a case, until one goes `way`; `n` counts them all.
    fn go(
        &mut self,
        (case, mentions): (&Case, &'l Mentions),
        options: Options,
        n: &mut u32,
        into: &mut Weighed<'l>,
        way: Option<usize>,
    ) {
        for t in 0..TRIES {
            if self.looks == 0 || way.is_some_and(|way| self.ways[way].gone) {
                break;
            }
            *n += 1;
            // Behind every number of a draw that is taken elsewhere, and of the same parity: an even one starts from the
            // world that the program starts from.
            let draw = options.runs.saturating_mul(MORE).saturating_add(*n * TRIES + t);
            if let Some(start) = self.made(case, mentions, options.seed, (draw, t)) {
                self.weigh(start, into);
            }
        }
    }

    /// What is said of the inputs, the rest drawn. The first time the world is the one the program starts from: a call that
    /// breaks something there is one that anybody can make.
    fn made(&mut self, case: &Case, mentions: &'l Mentions, seed: u64, (n, t): (u32, u32)) -> Option<Start<'l>> {
        let (lir, at) = (self.at.lir, self.at);
        let (start, steps) = draw::start(at, self.decl, mentions, seed, n);
        self.looks = self.looks.saturating_sub(steps);
        let mut start = start?;
        let mut rng = Rng::new(seed_for(seed, &format!("{}#case", self.decl.info(lir).qualified), u64::from(n)));
        let around = start.world.clone();
        let mut machine = at.fork();
        let Encoder { terms, sorts, .. } = &mut *self.enc;
        let vars = |of: &[TermId]| -> Vec<Option<&Part>> { of.iter().map(|&v| said_of(terms, case, v)).collect() };
        let (mut args, world) = (vars(&self.inputs.args), vars(&self.inputs.world));
        if let Some(copy) = self.decl.copy_of(lir) {
            // The rows that somebody may read are what they are for who asks, of whom the terms say nothing.
            args.splice(..copy.views.len().min(args.len()), [None]);
        }
        let new = Draw::new(&mut rng, Around::world(&around), mentions);
        let mut filler = Filler { terms, sorts, machine: &mut machine, new };
        for ((to, part), p) in start.args.iter_mut().zip(args).zip(self.decl.asked(lir)) {
            filler.put(to, part, &p.ty, &p.check);
        }
        for ((to, part), s) in start.world.iter_mut().zip(world).zip(&lir.states).filter(|_| t > 0) {
            if s.role == StateRole::Program {
                filler.put(to, part, &s.ty, &s.check);
            }
        }
        draw::owns(&mut machine, self.decl, &start.world, &mut start.args, &mut rng);
        Some(start)
    }

    /// Holds one run against the terms.
    fn weigh(&mut self, start: Start<'l>, into: &mut Weighed<'l>) {
        let Weighed { audit, seen, tried } = into;
        let look = self.look(&start);
        tried.extend(look.tried.iter().copied());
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
        let broken = self.broken(&look);
        let stopped = look.stopped.as_ref().filter(|_| broken.is_none() && look.at.is_none() && look.enters);
        let call = || draw::call(self.at.lir, self.decl, &start);
        Stopped::note(&mut audit.stopped, self.at.lir, stopped, &look.fell, call);
        match broken {
            Some(at) if seen.get(&at).is_some_and(|s| s.broken.is_none()) => {
                let broken = Broken { unseen: look.unseen, ..self.smallest(start, at) };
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
        Broken { from_the_start: start.world == at.world, says, start, unseen: false }
    }

    /// The one claim a run is sure to have ended at.
    fn broken(&self, look: &Look) -> Option<usize> {
        if let Some(sure) = look.that(Bears::Breaks).next().or(look.at) {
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
        // A failure is held against what stands at its place alone.
        let Some(d) = &look.stopped else { return false };
        self.enc.elsewhere.iter().any(|end| ends_so(end, d))
            || self.enc.log.iter().enumerate().skip(self.enc.of_inputs).any(|(n, e)| match e {
                Entry::Fact { owed: Some(o), .. } => ends_so(&o.end, d) && look.facts.get(&n) != Some(&true),
                _ => false,
            })
    }

    /// Runs from `start`, and works out the terms there.
    fn look(&mut self, start: &Start<'l>) -> Look {
        let ran = self.run_from(start);
        let mut look = Look {
            claims: BTreeMap::new(),
            facts: BTreeMap::new(),
            tried: Vec::new(),
            at: None,
            unseen: false,
            stopped: None,
            ended: matches!(ran.ended, Ended::Gives(_) | Ended::Fails(_)),
            enters: ran.enters(self.at.lir, self.decl),
            failed: None,
            fell: ran.trail.failed.clone(),
            wrong: Vec::new(),
        };
        if let Ended::Undecided = ran.ended {
            return look;
        }
        let lir = self.at.lir;
        let mut vars = BTreeMap::new();
        let types = self.decl.params(lir).iter().map(|p| &p.ty).zip(&ran.args).zip(&self.inputs.args);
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
        let (log, ways) = (std::mem::take(&mut self.enc.log), std::mem::take(&mut self.enc.ways));
        let (decl, hidden, comes_back) = (self.decl, self.enc.hidden > 0, self.comes_back);
        let mut model = Model::new(self.enc, self.at, vars, self.looks);
        // What is asked of what the declaration gives, once in each call of it.
        let of_the_call = |end: &End| {
            let End::Stop { span, .. } = end else { return false };
            let post = match decl {
                Decl::Fn(f) => &lir.func(f).post,
                Decl::Rule(r) => &lir.rule(r).post,
            };
            *span == decl.info(lir).span || post.iter().any(|c| c.span == *span)
        };
        // The error of a failure is that of many operations, here and in what is called, and of a `fail`. Its place tells.
        // The text of a default is worked out for each caller, so of that only what this one asked for is its own.
        let body = decl.body(lir).expr().map(|e| e.span);
        let is_own = |s: Span| body.is_some_and(|b| b.file == s.file && b.lo <= s.lo && s.hi <= b.hi);
        let in_the_text = |end: &End| matches!(end, End::Stop { span, .. } if is_own(*span));
        let failed = ran.trail.failed_at();
        let failed_here = |c: &Claim| {
            !matches!(ran.ended, Ended::Fails(_))
                || failed.is_some_and(|f| f.place == place(c.span) && (!f.is_below || is_own(c.span)))
        };
        // Whether the run was stopped before here, by what somebody else answers for.
        let mut over = false;
        for (n, entry) in log.iter().enumerate() {
            match entry {
                Entry::Fact { term, path, since, owed, .. } => {
                    let Some(truth) = model.truth(*term) else { continue };
                    look.facts.insert(n, truth);
                    look.tried.extend(is_there(&mut model, path, look.ended).then_some(n));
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
                        _ if ends && failed_here(c) => Bears::Maybe,
                        _ => Bears::Not,
                    };
                    // What a run was stopped before it did not come to. That an arm takes the value is asked of every
                    // run that gets past the `match`; and what the terms do not say of a member, the evaluator does.
                    let past = ran.trail.past.contains(&(c.span.file.0, c.span.lo, c.span.hi));
                    let came = match path {
                        _ if c.goal == Terms::FALSE => past,
                        Some(path) => path,
                        None => past,
                    };
                    let of_the_call = of_the_call(&c.end);
                    if ends
                        && look.at.is_none_or(|at| look.claims[&at].1 == Bears::Not)
                        && (of_the_call || in_the_text(&c.end))
                    {
                        look.at = Some(n);
                        look.unseen = hidden && !(of_the_call && !comes_back) && bears == Bears::Not;
                    }
                    look.claims.insert(n, (look.ended && came || bears == Bears::Breaks, bears));
                }
            }
        }
        if let Some((came, _)) = look.at.and_then(|at| look.claims.get_mut(&at)) {
            *came = true;
        }
        for (went, way) in self.ways.iter_mut().zip(&ways).filter(|(went, _)| !went.gone) {
            let goes = goes(&mut model, way);
            went.note(way, goes, look.ended, |at| ran.trail.past.contains(&place(at)));
            if went.never && goes == Some(true) && look.ended {
                look.wrong.push(format!(
                    "the run goes where none does: {}",
                    way.when.iter().map(|&t| model.show(t)).collect::<Vec<_>>().join(" and ")
                ));
            }
        }
        if let Some(o) = self.outcome {
            same(&mut model, o, &ran.ended, gave, &world, (self.at.lir.has_labels(), &mut look.wrong));
        }
        self.looks = model.looks;
        (self.enc.log, self.enc.ways) = (log, ways);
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

/// What a case says of a variable.
pub(crate) fn said_of<'c>(terms: &Terms, case: &'c Case, var: TermId) -> Option<&'c Part> {
    if let Ok(Term { op: Op::Var(n, _), .. }) = terms.op(var) { case.get(n) } else { None }
}

/// Whether a run that breaks a claim with this end is stopped like that.
pub fn ends_so(end: &End, d: &Diag) -> bool {
    matches!(end, End::Stop { code, span, says } if d.code == *code && d.span == Some(*span) && d.message.starts_with(says.as_str()))
}

/// Whether a run was where a fact was learned, as far as the terms say so: where they do not, one that was stopped may
/// have been stopped before. Of any other run the fact is true, and that shows nothing.
fn is_there(model: &mut Model<'_, '_>, path: &[TermId], ended: bool) -> bool {
    path.iter().all(|&p| model.truth(p).unwrap_or(ended))
}

/// Every fact is true of a run that ended. The answer is which of them the run was held against.
pub(crate) fn truth_of_facts(
    model: &mut Model<'_, '_>,
    log: &[Entry],
    but: &[std::ops::Range<usize>],
    wrong: &mut Vec<String>,
) -> Vec<usize> {
    let mut tried = Vec::new();
    for (n, entry) in log.iter().enumerate() {
        let Entry::Fact { term, path, .. } = entry else { continue };
        if but.iter().any(|entries| entries.contains(&n)) {
            continue;
        }
        if let Some(is_so) = model.truth(*term) {
            tried.extend(is_there(model, path, true).then_some(n));
            if !is_so {
                wrong.push(format!("fact {n} is false: {}", model.show(*term)));
            }
        }
    }
    tried
}

/// The places of the code that says `uses`, entries of the log, but for those that some run was held against. Of a claim
/// before the one in question another ruling speaks.
pub(crate) fn untested(
    log: &[Entry],
    uses: impl IntoIterator<Item = usize>,
    tried: &BTreeSet<usize>,
) -> BTreeSet<Past> {
    let of = |n: usize| if let Some(Entry::Fact { at, .. }) = log.get(n) { *at } else { None };
    uses.into_iter().filter(|n| !tried.contains(n)).filter_map(of).map(place).collect()
}

/// Such places, for whoever shows them.
pub(crate) fn spans<'a>(all: impl IntoIterator<Item = &'a Past>) -> impl Iterator<Item = Span> {
    all.into_iter().map(|&(file, lo, hi)| Span::new(FileId(file), lo, hi))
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
