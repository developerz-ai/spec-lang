//! What evaluation came to: which way each choice of the program went. A run is told nothing of it, and its result does
//! not hang on it.
//!
//! | A place | Goes one way | The other |
//! |---|---|---|
//! | the condition of a `@guard`, an `if`, a `while` | it is true | it is false |
//! | the body of a `fn` or rule, by the name of its declaration | it is run | |
//! | the left of `implies` | it is met | it is not |
//! | an arm of a `match` | it is taken | |
//! | two `Int`s compared by `<` `<=` `>` `>=` | nearest on the side that holds | nearest on the side that does not |

use crate::interp::DEFAULT_BUDGET;
use spec_lang_ir::CmpOp;
use spec_lang_syntax::Span;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// Where a choice stands in the text: file, first and last byte. A comparison is the place of its right operand.
pub type Place = (u32, u32, u32);

/// What is watched, and which ways it went. Forks of an interpreter share one.
#[derive(Debug, Default)]
pub struct Watch {
    /// Everything; else only the premises of `implies`, which cost next to nothing.
    pub all: bool,
    pub meter: Meter,
    came: RefCell<Came>,
    count: Cell<u64>,
    /// The run in words, when somebody wants to read it.
    pub(crate) log: Option<RefCell<Log>>,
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

/// The evaluation steps of many runs, on any number of threads. A run counts when its interpreter is dropped.
#[derive(Clone, Debug, Default)]
pub struct Meter {
    allowed: Allowance,
    spent: Arc<AtomicU64>,
    most: Arc<AtomicU64>,
}

impl Meter {
    pub fn of(allowed: Allowance) -> Meter {
        Meter { allowed, ..Meter::default() }
    }

    /// Whether a run came to the end of what it may take, or all of them together.
    pub fn ran_out(&self) -> bool {
        self.left() == 0 || self.most() >= self.allowed.each
    }

    /// What the longest run took.
    pub fn most(&self) -> u64 {
        self.most.load(Ordering::Relaxed)
    }

    pub fn spent(&self) -> u64 {
        self.spent.load(Ordering::Relaxed)
    }

    pub fn left(&self) -> u64 {
        self.allowed.together.saturating_sub(self.spent())
    }
}

/// What one interpreter may still spend.
#[derive(Debug)]
pub(crate) struct Fuel {
    pub(crate) left: u64,
    full: u64,
    meter: Option<Meter>,
}

impl Fuel {
    /// What one run may spend, or what the runs it is one of may still spend together, whichever is less.
    pub(crate) fn of(meter: Option<Meter>) -> Fuel {
        let full = meter.as_ref().map_or(DEFAULT_BUDGET, |m| m.left().min(m.allowed.each).min(DEFAULT_BUDGET));
        Fuel { left: full, full, meter }
    }
}

impl Drop for Fuel {
    fn drop(&mut self) {
        if let Some(meter) = &self.meter {
            let took = self.full - self.left;
            meter.spent.fetch_add(took, Ordering::Relaxed);
            meter.most.fetch_max(took, Ordering::Relaxed);
        }
    }
}

/// Which ways the choices went that a run came to.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Came {
    pub choices: BTreeMap<Place, Ways>,
    pub edges: BTreeMap<Place, Edge>,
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

    /// The lines there are so far, and how many more there would be.
    pub fn lines(&self) -> (Vec<String>, usize) {
        self.log.as_ref().map(|log| (log.borrow().lines.clone(), log.borrow().left_out)).unwrap_or_default()
    }

    /// Take what has been seen so far.
    pub fn take(&self) -> Came {
        self.came.take()
    }

    /// How many choices were noted.
    pub(crate) fn count(&self) -> u64 {
        self.count.get()
    }

    pub(crate) fn premise(&self, at: Span, met: bool) {
        self.choice(at, met);
    }

    pub(crate) fn went(&self, at: Span, yes: bool) {
        if self.all {
            self.choice(at, yes);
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

fn nearer(best: &mut Option<u128>, new: Option<u128>) {
    *best = best.iter().copied().chain(new).min();
}

impl Came {
    /// This and what another run came to.
    pub fn add(&mut self, other: Came) {
        for (at, ways) in other.choices {
            let mine = self.choices.entry(at).or_default();
            *mine = Ways { yes: mine.yes || ways.yes, no: mine.no || ways.no, last: mine.last.max(ways.last) };
        }
        for (at, edge) in other.edges {
            let mine = self.edges.entry(at).or_default();
            nearer(&mut mine.holds, edge.holds);
            nearer(&mut mine.fails, edge.fails);
        }
    }
}
