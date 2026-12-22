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

use spec_lang_ir::CmpOp;
use spec_lang_syntax::Span;
use std::cell::RefCell;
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
}

/// The evaluation steps of many runs together, on any number of threads, and how many they may take. A run counts when
/// its interpreter is dropped.
#[derive(Clone, Debug)]
pub struct Meter {
    spent: Arc<AtomicU64>,
    allowed: u64,
}

impl Default for Meter {
    fn default() -> Self {
        Meter::of(u64::MAX)
    }
}

impl Meter {
    pub fn of(allowed: u64) -> Meter {
        Meter { spent: Arc::default(), allowed }
    }

    pub fn spent(&self) -> u64 {
        self.spent.load(Ordering::Relaxed)
    }

    pub fn left(&self) -> u64 {
        self.allowed.saturating_sub(self.spent())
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
    /// A run's budget, or what the runs it is one of may still spend together, whichever is less.
    pub(crate) fn of(budget: u64, meter: Option<Meter>) -> Fuel {
        let full = meter.as_ref().map_or(budget, |m| m.left().min(budget));
        Fuel { left: full, full, meter }
    }
}

impl Drop for Fuel {
    fn drop(&mut self) {
        if let Some(meter) = &self.meter {
            meter.spent.fetch_add(self.full - self.left, Ordering::Relaxed);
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
        Watch { all, meter, came: RefCell::default() }
    }

    /// Take what has been seen so far.
    pub fn take(&self) -> Came {
        self.came.take()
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
        let mut came = self.came.borrow_mut();
        let ways = came.choices.entry(place(at)).or_default();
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
            *mine = Ways { yes: mine.yes || ways.yes, no: mine.no || ways.no };
        }
        for (at, edge) in other.edges {
            let mine = self.edges.entry(at).or_default();
            nearer(&mut mine.holds, edge.holds);
            nearer(&mut mine.fails, edge.fails);
        }
    }
}
