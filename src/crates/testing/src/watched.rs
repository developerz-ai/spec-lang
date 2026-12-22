//! What the runs of a check came to, over all the threads they were on.

use spec_lang_engine::watch::{Came, Meter, Watch};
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
    meter: Meter,
    came: Arc<Mutex<Came>>,
}

impl Together {
    /// Watch every choice, or the premises of laws alone; so many evaluation steps are allowed on all threads together.
    pub(crate) fn of(all: bool, meter: Meter) -> Self {
        Together { all, meter, came: Arc::default() }
    }

    pub(crate) fn watch(&self) -> Watched {
        Watched { by: Rc::new(Watch::of(self.all, self.meter.clone())), together: self.came.clone() }
    }
}

impl Watched {
    pub(crate) fn together(&self) -> Together {
        Together { all: self.by.all, meter: self.by.meter.clone(), came: self.together.clone() }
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
