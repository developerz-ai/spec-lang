//! What evaluation came to: which way each choice of the program went. A run is told nothing of it, and its result does
//! not hang on it.
//!
//! | A place | Goes one way | The other |
//! |---|---|---|
//! | the condition of a `@guard`, an `if`, a `while` | it is true | it is false |
//! | the body of a `fn` or rule, by the name of its declaration | it is run | |
//! | the left of `implies` | it is met | it is not |
//! | what a test asserts or expects | it is asked | |
//! | an arm of a `match` | it is taken | |
//! | two `Int`s compared by `<` `<=` `>` `>=` | nearest on the side that holds | nearest on the side that does not |

use crate::fill::{AtHole, Reached};
use crate::interp::DEFAULT_BUDGET;
use crate::machine::Installed;
use crate::value::Value;
use crate::world::World;
use spec_lang_diag::Diag;
use spec_lang_ir::{CmpOp, DeclRef, HandlerId, Program, RuleDecl};
use spec_lang_syntax::Span;
use std::cell::{Cell, RefCell};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// What is said of a run that was stopped for want of steps.
const OUT_OF_STEPS: &str = "the evaluation budget ran out (a loop that does not end?)";

/// Whether a run was stopped for want of steps, by what is said of it.
pub fn is_out_of_steps(d: &Diag) -> bool {
    d.code == "E-RUNTIME" && d.message == OUT_OF_STEPS
}

/// Where a choice stands in the text: file, first and last byte. A comparison is the place of its right operand.
pub type Place = (u32, u32, u32);

/// What is watched, and which ways it went. Forks of an interpreter share one.
#[derive(Debug, Default)]
pub struct Watch {
    /// Everything; else only the premises that stand in `text`.
    pub all: bool,
    /// The check that runs: nobody asks for the premises of the program's own bodies.
    text: Cell<Option<Span>>,
    apart: Cell<bool>,
    pub meter: Meter,
    /// Counts the runs of [`Watch::metered`] once more, for whoever asks what those alone take.
    beside: RefCell<Option<Meter>>,
    /// While [`Watch::for_nobody`] runs.
    for_nobody: Cell<bool>,
    came: RefCell<Came>,
    count: Cell<u64>,
    /// The run in words, when somebody wants to read it.
    pub(crate) log: Option<RefCell<Log>>,
    calls: Option<RefCell<Calls>>,
    pub(crate) at_hole: Option<AtHole>,
}

/// One call as it was made: its arguments, those it left to their defaults too, the world it was made in, the time it was
/// there, and who answered for each handler.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Made {
    pub to: DeclRef,
    pub args: Vec<Value>,
    pub world: World,
    /// Since the world began, in nanoseconds.
    pub now: i128,
    pub answers: BTreeMap<HandlerId, Installed>,
}

/// The calls of some declarations, each once, up to so many.
#[derive(Debug, Default)]
struct Calls {
    of: BTreeSet<DeclRef>,
    made: BTreeSet<Made>,
    most: usize,
}

/// The lines of a run, the first so many of them.
#[derive(Debug, Default)]
pub struct Log {
    pub(crate) depth: usize,
    lines: Vec<String>,
    most: usize,
    left_out: usize,
}

impl Log {
    pub(crate) fn line(&mut self, says: String) {
        if self.lines.len() < self.most {
            self.lines.push(format!("{:width$}{says}", "", width = 2 * self.depth));
        } else {
            self.left_out += 1;
        }
    }
}

/// How many evaluation steps runs may take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Allowance {
    pub together: u64,
    /// Any one of them; never more than [`crate::DEFAULT_BUDGET`].
    pub each: u64,
}

impl Default for Allowance {
    fn default() -> Self {
        Allowance { together: u64::MAX, each: DEFAULT_BUDGET }
    }
}

/// The evaluation steps that some runs took.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Took {
    pub steps: u64,
    /// Those of the longest run.
    pub longest: u64,
    /// Those of the longest run that was not [`Watch::metered`] apart.
    pub rest: u64,
}

impl Took {
    /// These runs and the others.
    pub fn and(self, others: Took) -> Took {
        let steps = self.steps + others.steps;
        Took { steps, longest: self.longest.max(others.longest), rest: self.rest.max(others.rest) }
    }

    /// These runs without those of them that were metered apart, which took `apart`.
    pub fn without(self, apart: Took) -> Took {
        Took { steps: self.steps - apart.steps, longest: self.rest, rest: self.rest }
    }
}

/// The evaluation steps of many runs, on any number of threads. A run counts when its interpreter is dropped.
#[derive(Clone, Debug, Default)]
pub struct Meter {
    allowed: Allowance,
    spent: Arc<AtomicU64>,
    most: Arc<AtomicU64>,
    /// The most of a run that no other meter counts too.
    rest: Arc<AtomicU64>,
    /// Whether a run was stopped for want of steps.
    ran_out: Arc<AtomicBool>,
}

impl Meter {
    pub fn of(allowed: Allowance) -> Meter {
        Meter { allowed, ..Meter::default() }
    }

    /// Whether a run was stopped, for it may take no more or all of them together may not. The last step it asked for can
    /// have been many at once, so some may be left; and one that ended with its last step was not stopped.
    pub fn ran_out(&self) -> bool {
        self.ran_out.load(Ordering::Relaxed)
    }

    /// What the longest run took.
    pub fn most(&self) -> u64 {
        self.most.load(Ordering::Relaxed)
    }

    pub fn spent(&self) -> u64 {
        self.spent.load(Ordering::Relaxed)
    }

    pub fn took(&self) -> Took {
        Took { steps: self.spent(), longest: self.most(), rest: self.rest.load(Ordering::Relaxed) }
    }

    pub fn left(&self) -> u64 {
        self.allowed.together.saturating_sub(self.spent())
    }

    /// Whether runs that took so much would not come to the end of what is allowed.
    pub fn allows(&self, took: Took) -> bool {
        took.steps < self.left() && took.longest < self.allowed.each
    }

    /// Count runs that are not made again as if they were.
    pub fn charge(&self, took: Took) {
        self.spent.fetch_add(took.steps, Ordering::Relaxed);
        self.most.fetch_max(took.longest, Ordering::Relaxed);
        self.rest.fetch_max(took.rest, Ordering::Relaxed);
    }

    /// What the runs of `work` take, which are the only ones while it works.
    pub fn during<T>(&self, work: impl FnOnce() -> T) -> (T, Took) {
        let before = self.took();
        self.most.store(0, Ordering::Relaxed);
        self.rest.store(0, Ordering::Relaxed);
        let done = work();
        let took = Took { steps: self.spent() - before.steps, ..self.took() };
        self.charge(Took { steps: 0, ..before });
        (done, took)
    }
}

/// What one interpreter may still spend.
#[derive(Debug)]
pub(crate) struct Fuel {
    pub(crate) left: Cell<u64>,
    pub(crate) full: u64,
    meter: Option<Meter>,
    beside: Option<Meter>,
    ran_out: Cell<bool>,
}

impl Fuel {
    /// What one run may spend, or what the runs it is one of may still spend together, whichever is less.
    pub(crate) fn of(watch: Option<&Watch>) -> Fuel {
        if let Some(w) = watch.filter(|w| w.counts_nobody()) {
            return Fuel::no_more_than(w.meter.allowed.each.min(DEFAULT_BUDGET));
        }
        let full = watch.map_or(DEFAULT_BUDGET, |w| w.meter.left().min(w.meter.allowed.each).min(DEFAULT_BUDGET));
        let (meter, beside) = (watch.map(|w| w.meter.clone()), watch.and_then(|w| w.beside.borrow().clone()));
        Fuel { left: Cell::new(full), full, meter, beside, ran_out: Cell::default() }
    }

    /// So many steps, which nobody counts.
    pub(crate) fn no_more_than(steps: u64) -> Fuel {
        Fuel { left: Cell::new(steps), full: steps, meter: None, beside: None, ran_out: Cell::default() }
    }

    /// The run ends here, for want of steps.
    #[cold]
    pub(crate) fn ran_out(&self, at: Span) -> Diag {
        self.ran_out.set(true);
        Diag::error("E-RUNTIME", at, OUT_OF_STEPS)
    }

    /// `false`, and nothing is spent, where there is not so much.
    #[inline]
    pub(crate) fn spend(&self, steps: u64) -> bool {
        let left = self.left.get().checked_sub(steps);
        left.is_some_and(|left| {
            self.left.set(left);
            true
        })
    }
}

impl Drop for Fuel {
    fn drop(&mut self) {
        let steps = self.full - self.left.get();
        let rest = if self.beside.is_none() { steps } else { 0 };
        for meter in [&self.meter, &self.beside].into_iter().flatten() {
            meter.charge(Took { steps, longest: steps, rest });
            meter.ran_out.fetch_or(self.ran_out.get(), Ordering::Relaxed);
        }
    }
}

/// Which ways the choices went that a run came to.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Came {
    pub choices: BTreeMap<Place, Ways>,
    pub edges: BTreeMap<Place, Edge>,
    /// What choices are made of: each operand of an `and` or an `or`, and each link of a comparison, by its right side.
    pub parts: BTreeMap<Place, Ways>,
    pub largest: Largest,
}

/// How large the values were that runs were asked of: those that were drawn, and what a trace left in the states.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Largest {
    /// The characters of a text.
    pub text: usize,
    /// The items of a list, a set or a map.
    pub items: usize,
}

impl Largest {
    #[must_use]
    pub fn and(self, other: Largest) -> Largest {
        Largest { text: self.text.max(other.text), items: self.items.max(other.items) }
    }

    fn of(v: &Value) -> Largest {
        let all = |of: &mut dyn Iterator<Item = &Value>| of.map(Largest::of).fold(Largest::default(), Largest::and);
        let many = |n: usize, of: Largest| of.and(Largest { items: n, ..Largest::default() });
        match v {
            Value::Text(t) => Largest { text: t.chars().count(), items: 0 },
            Value::List(xs) | Value::Array(xs) => many(xs.len(), all(&mut xs.iter())),
            Value::Set(xs) => many(xs.len(), all(&mut xs.iter())),
            Value::Map(m) => many(m.len(), all(&mut m.iter().flat_map(|(k, v)| [k, v]))),
            Value::Tuple(of) | Value::Record(_, of) | Value::Variant(_, _, of) => all(&mut of.iter()),
            _ => Largest::default(),
        }
    }
}

/// Whether a choice went the one way, and the other.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ways {
    pub yes: bool,
    pub no: bool,
    /// The number of the last time among all the choices of its thread: what is wrong at the end of a run is near those
    /// with the highest.
    pub last: u64,
}

/// How near two numbers came to where their comparison turns: the smallest distance between them on the side where it
/// holds, and on the other.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Edge {
    pub holds: Option<u128>,
    pub fails: Option<u128>,
}

impl Watch {
    /// Every choice, or the premises alone.
    pub fn of(all: bool, meter: Meter) -> Watch {
        Watch { all, meter, ..Watch::default() }
    }

    /// One that writes the first `most` lines of what is run.
    pub fn logging(most: usize) -> Watch {
        Watch { log: Some(RefCell::new(Log { most, ..Log::default() })), ..Watch::default() }
    }

    /// One that keeps the calls of `of`, from outside and from inside other bodies, the first `most` that are not alike.
    pub fn calling(of: BTreeSet<DeclRef>, meter: Meter, most: usize) -> Watch {
        Watch { meter, calls: Some(RefCell::new(Calls { of, most, ..Calls::default() })), ..Watch::default() }
    }

    /// Whether it wants to hear of every step, so that none may be left out.
    pub(crate) fn is_told_all(&self) -> bool {
        self.all || self.log.is_some()
    }

    /// Whether it wants to hear of calls.
    pub(crate) fn is_told_calls(&self) -> bool {
        self.calls.is_some()
    }

    /// One that keeps where the first `most` runs were that came to `hole`.
    pub fn at_hole(hole: Place, meter: Meter, most: usize) -> Watch {
        Watch {
            meter,
            at_hole: Some(AtHole { hole, most, reached: RefCell::default(), answers: RefCell::default() }),
            ..Watch::default()
        }
    }

    /// From here on the hole gives these, one each time that a run comes to it.
    pub fn answers(&self, all: Vec<Value>) {
        if let Some(at) = &self.at_hole {
            at.answers.replace(all);
        }
    }

    /// Take the runs that came to the hole since somebody last asked.
    pub fn reached(&self) -> Vec<Reached> {
        self.at_hole.as_ref().map(|at| at.reached.take()).unwrap_or_default()
    }

    /// The calls that were made so far.
    pub fn made(&self) -> Vec<Made> {
        self.calls.as_ref().map(|calls| calls.borrow().made.iter().cloned().collect()).unwrap_or_default()
    }

    pub(crate) fn called(
        &self,
        to: DeclRef,
        args: impl FnOnce() -> Vec<Value>,
        world: &World,
        answers: &BTreeMap<HandlerId, Installed>,
    ) {
        let Some(calls) = &self.calls else { return };
        let mut calls = calls.borrow_mut();
        if calls.of.contains(&to) && calls.made.len() < calls.most {
            let (now, world) = (world.now, World::new(world.states.clone()));
            calls.made.insert(Made { to, args: args(), world, now, answers: answers.clone() });
        }
    }

    /// The lines there are so far, and how many more there would be.
    pub fn lines(&self) -> (Vec<String>, usize) {
        self.log.as_ref().map(|log| (log.borrow().lines.clone(), log.borrow().left_out)).unwrap_or_default()
    }

    /// A run is asked of these values, or came to them.
    pub fn held(&self, values: &[Value]) {
        if self.all {
            let mut came = self.came.borrow_mut();
            came.largest = values.iter().map(Largest::of).fold(came.largest, Largest::and);
        }
    }

    /// Take what has been seen so far.
    pub fn take(&self) -> Came {
        self.came.take()
    }

    /// Watch the premises in this text from here on.
    pub fn reads(&self, text: Option<Span>) {
        self.text.set(text);
    }

    pub fn text(&self) -> Option<Span> {
        self.text.get()
    }

    /// `run`, which says nothing of the premises in the text: it only looks for something to ask them of.
    pub fn apart<T>(&self, run: impl FnOnce() -> T) -> T {
        self.apart.set(true);
        let given = run();
        self.apart.set(false);
        given
    }

    /// What `run` gives, and what its runs take, all of them on this thread. They count for the check as any others do.
    pub fn metered<T>(&self, run: impl FnOnce() -> T) -> (T, Took) {
        let own = Meter::default();
        let outer = self.beside.replace(Some(own.clone()));
        let given = run();
        self.beside.replace(outer);
        (given, own.took())
    }

    /// What `run` gives, whose runs count for no check, because another one like them does or because they ask nothing.
    /// Each of them may take what one run of the check may.
    pub fn for_nobody<T>(&self, run: impl FnOnce() -> T) -> T {
        let outer = self.for_nobody.replace(true);
        let given = run();
        self.for_nobody.set(outer);
        given
    }

    pub fn counts_nobody(&self) -> bool {
        self.for_nobody.get()
    }

    /// What `run` gives, and what that alone came to, the premises those in `text`. Whoever wants it counted adds it.
    pub fn alone<T>(&self, text: Option<Span>, run: impl FnOnce() -> T) -> (T, Came) {
        let (before, outer) = (self.take(), self.text.replace(text));
        let given = run();
        self.text.set(outer);
        let came = self.take();
        self.add(before);
        (given, came)
    }

    pub fn add(&self, came: Came) {
        self.came.borrow_mut().add(came);
    }

    pub(crate) fn premise(&self, at: Span, met: bool) {
        let is_asked_for = self.text.get().is_some_and(|text| is_in(place(at), text));
        if if is_asked_for { !self.apart.get() } else { self.all } {
            self.choice(at, met);
        }
    }

    pub(crate) fn went(&self, at: Span, yes: bool) {
        if self.all {
            self.choice(at, yes);
        }
    }

    /// An operand or a comparison held, or did not.
    pub(crate) fn part(&self, at: Span, yes: bool) {
        if self.all {
            let mut came = self.came.borrow_mut();
            let ways = came.parts.entry(place(at)).or_default();
            *(if yes { &mut ways.yes } else { &mut ways.no }) = true;
        }
    }

    fn choice(&self, at: Span, yes: bool) {
        self.count.set(self.count.get() + 1);
        let mut came = self.came.borrow_mut();
        let ways = came.choices.entry(place(at)).or_default();
        ways.last = self.count.get();
        *(if yes { &mut ways.yes } else { &mut ways.no }) = true;
    }

    pub(crate) fn compared(&self, op: CmpOp, a: i128, b: i128, at: Span) {
        let holds = match op {
            CmpOp::Lt => a < b,
            CmpOp::Le => a <= b,
            CmpOp::Gt => a > b,
            CmpOp::Ge => a >= b,
            CmpOp::Eq | CmpOp::Ne | CmpOp::In => return,
        };
        if self.all {
            let mut came = self.came.borrow_mut();
            let edge = came.edges.entry(place(at)).or_default();
            nearer(if holds { &mut edge.holds } else { &mut edge.fails }, Some(a.abs_diff(b)));
        }
    }
}

pub fn place(at: Span) -> Place {
    (at.file.0, at.lo, at.hi)
}

fn is_in((file, lo, hi): Place, text: Span) -> bool {
    text.file.0 == file && text.lo <= lo && hi <= text.hi
}

fn nearer(best: &mut Option<u128>, new: Option<u128>) {
    *best = best.iter().copied().chain(new).min();
}

impl Came {
    /// This, without what stands in `text`.
    pub fn but(mut self, text: Option<Span>) -> Came {
        self.choices.retain(|at, _| text.is_none_or(|text| !is_in(*at, text)));
        self
    }

    /// The program's own `fn`s and rules that ran, the one that was called last first: what is wrong at the end of a run
    /// is seldom far from there.
    pub fn reached(&self, p: &Program) -> Vec<DeclRef> {
        let last = |d: DeclRef| {
            let rule = if let DeclRef::Rule(r) = d { Some(p.rule(r)) } else { None };
            let clauses = rule.into_iter().flat_map(RuleDecl::clauses).map(|(_, g)| g.cond.span);
            let places = std::iter::once(p.info(d).name_span).chain(clauses);
            places.filter_map(|at| Some(self.choices.get(&place(at))?.last)).max()
        };
        let mut called: Vec<(Reverse<u64>, DeclRef)> = p.own().filter_map(|d| Some((Reverse(last(d)?), d))).collect();
        called.sort_by_key(|(last, _)| *last);
        called.into_iter().map(|(_, d)| d).collect()
    }

    /// This and what another run came to.
    pub fn add(&mut self, other: Came) {
        self.largest = self.largest.and(other.largest);
        for (mine, more) in [(&mut self.choices, other.choices), (&mut self.parts, other.parts)] {
            for (at, ways) in more {
                let mine = mine.entry(at).or_default();
                *mine = Ways { yes: mine.yes || ways.yes, no: mine.no || ways.no, last: mine.last.max(ways.last) };
            }
        }
        for (at, edge) in other.edges {
            let mine = self.edges.entry(at).or_default();
            nearer(&mut mine.holds, edge.holds);
            nearer(&mut mine.fails, edge.fails);
        }
    }
}
