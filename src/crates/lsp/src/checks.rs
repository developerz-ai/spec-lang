//! The checks of a program, run beside the server: one can take seconds, and an editor asks for something else
//! meanwhile.

use spec_lang_cache::{Runs, Store};
use spec_lang_diag::Diag;
use spec_lang_testing::{Config, checks};
use spec_lang_types::Checked;
use spec_lang_verbs::Loaded;
use spec_lang_world::stack::with_stack;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, PoisonError};

/// The message a run sends to the server itself when it has something to say.
pub(crate) const NEWS: &str = "$/spec-lang/checks";

/// One run of every check of a program. It ends early when this is dropped.
pub(crate) struct Run(Arc<Shared>);

#[derive(Default)]
struct Shared {
    found: Mutex<Vec<Diag>>,
    done: AtomicBool,
    stop: AtomicBool,
}

impl Shared {
    fn found(&self) -> std::sync::MutexGuard<'_, Vec<Diag>> {
        self.found.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Run {
    pub(crate) fn start(program: Arc<Loaded<Checked>>, store: Arc<Store>, tell: Sender<Option<String>>) -> Run {
        let shared = Arc::new(Shared::default());
        let run = Run(Arc::clone(&shared));
        std::thread::spawn(move || {
            let news = || {
                // The server may have ended.
                let _ = tell.send(Some(format!(r#"{{"method":"{NEWS}"}}"#)));
            };
            with_stack(|| {
                let mut runs = Runs::new(&program.program, program.index(), Config::default(), &store);
                for check in checks(&program.program.prog) {
                    if shared.stop.load(Ordering::Relaxed) {
                        return;
                    }
                    if let Some(d) = runs.check(check).diag {
                        shared.found().push(d);
                        news();
                    }
                }
            });
            shared.done.store(true, Ordering::Release);
            news();
        });
        run
    }

    /// What was found since this was last asked, and whether that is the last of it.
    pub(crate) fn news(&self) -> (Vec<Diag>, bool) {
        // Asked first: what is found before the end is there when the end is.
        let done = self.0.done.load(Ordering::Acquire);
        (std::mem::take(&mut *self.0.found()), done)
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        self.0.stop.store(true, Ordering::Relaxed);
    }
}
