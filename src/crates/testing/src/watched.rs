//! What the runs of a check came to, over all the threads they were on.

use spec_lang_engine::Shared;
use spec_lang_engine::watch::{Came, Meter, Watch};
use spec_lang_ir::DeclRef;
use spec_lang_syntax::Span;
use std::collections::BTreeSet;
use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};

/// The recorder of one thread's interpreters. What it holds goes to the others when it is dropped.
#[derive(Debug)]
pub(crate) struct Watched {
    pub(crate) by: Rc<Watch>,
    together: Arc<Mutex<Came>>,
}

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
    meter: Meter,
    came: Arc<Mutex<Came>>,
    /// What is known of the program already.
    pub(crate) shared: Option<Shared>,
}

impl Together {
    /// Watch every choice, or the premises of laws alone; so many evaluation steps are allowed on all threads together.
    pub(crate) fn of(all: bool, meter: Meter) -> Self {
        Together { all, meter, ..Together::default() }
    }

    /// Write down what is run, on one thread.
    pub(crate) fn logging(lines: usize) -> Self {
        Together { lines, ..Together::default() }
    }

    /// Keep the calls of `of`, on one thread.
    pub(crate) fn calling(of: BTreeSet<DeclRef>, most: usize, meter: Meter) -> Self {
        Together { calls: Some((of, most)), meter, ..Together::default() }
    }

    /// The same, for threads that need not work out again what is known of the program.
    pub(crate) fn knowing(self, shared: Option<Shared>) -> Self {
        Together { shared, ..self }
    }

    pub(crate) fn watch(&self) -> Watched {
        let by = match (&self.calls, self.lines) {
            (Some((of, most)), _) => Watch::calling(of.clone(), self.meter.clone(), *most),
            (None, 0) => Watch::of(self.all, self.meter.clone()),
            (None, lines) => Watch::logging(lines),
        };
        by.reads(self.text);
        Watched { by: Rc::new(by), together: self.came.clone() }
    }
}

impl Watched {
    pub(crate) fn together(&self) -> Together {
        let (text, meter, came) = (self.by.text(), self.by.meter.clone(), self.together.clone());
        Together { all: self.by.all, text, meter, came, ..Together::default() }
    }

    /// Take what this thread and those that are done came to.
    pub(crate) fn take(&self) -> Came {
        let mut came = std::mem::take(&mut *self.together.lock().unwrap_or_else(PoisonError::into_inner));
        came.add(self.by.take());
        came
    }
}

impl Drop for Watched {
    fn drop(&mut self) {
        self.together.lock().unwrap_or_else(PoisonError::into_inner).add(self.by.take());
    }
}
