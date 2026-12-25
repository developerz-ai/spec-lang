//! What the runs of a check came to, over all the threads they were on.

use spec_lang_engine::fill::Fills;
use spec_lang_engine::watch::{Came, Meter, Place, Took, Watch, place};
use spec_lang_ir::{DeclRef, TestId};
use spec_lang_syntax::Span;
use std::collections::BTreeSet;
use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};

/// The recorder of one thread's interpreters. What it holds goes to the others when it is dropped.
#[derive(Debug)]
pub(crate) struct Watched {
    pub(crate) by: Rc<Watch>,
    /// What stands at the holes of the program.
    pub(crate) fills: Option<Arc<Fills>>,
    together: Arc<Mutex<Came>>,
    counted: Counted,
}

/// The tests that a check starts from and has been counted for, on whichever thread.
type Counted = Arc<Mutex<BTreeSet<TestId>>>;

/// Everything another thread needs to watch the same check.
#[derive(Clone, Debug, Default)]
pub(crate) struct Together {
    all: bool,
    /// The check whose premises are asked for.
    text: Option<Span>,
    /// So many lines of what is run are written down.
    lines: usize,
    /// The calls of these are kept, up to so many.
    calls: Option<(BTreeSet<DeclRef>, usize)>,
    /// Where the runs are that come to this hole, up to so many.
    hole: Option<(Place, usize)>,
    fills: Option<Arc<Fills>>,
    meter: Meter,
    came: Arc<Mutex<Came>>,
    counted: Counted,
}

impl Together {
    /// Watch every choice, or the premises of laws alone; so many evaluation steps are allowed on all threads together.
    pub(crate) fn of(all: bool, meter: Meter) -> Self {
        Together { all, meter, ..Together::default() }
    }

    /// Watch what the check that is written there waits for.
    pub(crate) fn asking(text: Span, meter: Meter) -> Self {
        Together { text: Some(text), meter, ..Together::default() }
    }

    /// Write down what is run, on one thread.
    pub(crate) fn logging(lines: usize) -> Self {
        Together { lines, ..Together::default() }
    }

    /// Keep the calls of `of`, on one thread.
    pub(crate) fn calling(of: BTreeSet<DeclRef>, most: usize, meter: Meter) -> Self {
        Together { calls: Some((of, most)), meter, ..Together::default() }
    }

    /// Keep where the runs were that came to `hole`, on one thread.
    pub(crate) fn at_hole(hole: Span, most: usize, meter: Meter) -> Self {
        Together { hole: Some((place(hole), most)), meter, ..Together::default() }
    }

    /// With these at the holes of the program. Where the runs were that came to `hole` is kept, up to `most` of them.
    pub(crate) fn filled(meter: Meter, fills: Arc<Fills>, (hole, most): (Span, usize)) -> Self {
        Together { fills: Some(fills), ..Together::at_hole(hole, most, meter) }
    }

    pub(crate) fn watch(&self) -> Watched {
        let by = match (&self.calls, &self.hole, self.lines) {
            (Some((of, most)), ..) => Watch::calling(of.clone(), self.meter.clone(), *most),
            (None, Some((hole, most)), _) => Watch::at_hole(*hole, self.meter.clone(), *most),
            (None, None, 0) => Watch::of(self.all, self.meter.clone()),
            (None, None, lines) => Watch::logging(lines),
        };
        by.reads(self.text);
        let (together, counted) = (self.came.clone(), self.counted.clone());
        Watched { by: Rc::new(by), fills: self.fills.clone(), together, counted }
    }
}

impl Together {
    /// The check has come to this too.
    pub(crate) fn add(&self, came: Came) {
        self.came.lock().unwrap_or_else(PoisonError::into_inner).add(came);
    }

    /// Take what the check has come to so far.
    pub(crate) fn take(&self) -> Came {
        std::mem::take(&mut *self.came.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// The evaluation steps of all of them.
    pub(crate) fn took(&self) -> Took {
        self.meter.took()
    }
}

impl Watched {
    pub(crate) fn together(&self) -> Together {
        let (text, meter, came) = (self.by.text(), self.by.meter.clone(), self.together.clone());
        let (fills, counted) = (self.fills.clone(), self.counted.clone());
        Together { all: self.by.all, text, meter, came, fills, counted, ..Together::default() }
    }

    /// Whether the check is to be counted for the run of `t`: once, however many threads make it. What a run that counts
    /// for nobody starts from counts for nobody either.
    pub(crate) fn counts(&self, t: TestId) -> bool {
        !self.by.counts_nobody() && self.counted.lock().unwrap_or_else(PoisonError::into_inner).insert(t)
    }

    /// Another check begins, which has been counted for nothing.
    pub(crate) fn counts_anew(&self) {
        self.counted.lock().unwrap_or_else(PoisonError::into_inner).clear();
    }

    /// Take what this thread and those that are done came to.
    pub(crate) fn take(&self) -> Came {
        let mut came = std::mem::take(&mut *self.together.lock().unwrap_or_else(PoisonError::into_inner));
        came.add(self.by.take());
        came
    }
}

impl Drop for Watched {
    /// What no run took: the check has come to it before any.
    fn drop(&mut self) {
        let came = self.by.take();
        if came != Came::default() {
            self.together.lock().unwrap_or_else(PoisonError::into_inner).add(came);
        }
    }
}
