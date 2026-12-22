//! What the runs of a check came to, over all the threads they were on.

use spec_lang_engine::watch::{Came, Meter, Watch};
use spec_lang_syntax::Span;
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
    meter: Meter,
    came: Arc<Mutex<Came>>,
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

    pub(crate) fn watch(&self) -> Watched {
        let by = match self.lines {
            0 => Watch::of(self.all, self.meter.clone()),
            lines => Watch::logging(lines),
        };
        by.reads(self.text);
        Watched { by: Rc::new(by), together: self.came.clone() }
    }
}

impl Watched {
    pub(crate) fn together(&self) -> Together {
        let (text, meter) = (self.by.text(), self.by.meter.clone());
        Together { all: self.by.all, text, lines: 0, meter, came: self.together.clone() }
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
