//! The checks of a program, run beside the server: one can take seconds, and an editor asks for something else
//! meanwhile.

use spec_lang_cache::{Runs, Store};
use spec_lang_diag::Diag;
use spec_lang_ir::Program;
use spec_lang_testing::{Broke, Check, CheckResult, Config, Coverage, Heard, Status, checks, covered};
use spec_lang_types::Checked;
use spec_lang_verbs::edges::{Edges, edges};
use spec_lang_verbs::fill::{Filled, Tries, fill};
use spec_lang_verbs::repair::{Among, repair};
use spec_lang_verbs::story::{Story, told};
use spec_lang_verbs::{Loaded, Overlay, Project};
use spec_lang_world::stack::with_stack;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// A run that takes long says how far it is this often.
const BREATH: Duration = Duration::from_millis(500);
/// The message a run sends to the server itself when it has something to say.
pub(crate) const NEWS: &str = "$/spec-lang/checks";

/// Work on a program beside the server. It ends early when this is dropped.
pub(crate) struct Run(Arc<Shared>);

/// How one check ended.
pub(crate) struct Ended {
    /// The whole name of its declaration.
    pub(crate) decl: String,
    /// Its place in a `@cases`.
    pub(crate) row: Option<usize>,
    /// [`Check::name`].
    pub(crate) name: String,
    pub(crate) status: Status,
    pub(crate) evidence: String,
    pub(crate) diag: Option<Diag>,
}

/// What a run has found out.
pub(crate) enum News {
    /// How a check ended. One that is red may be told before, and then again with a smaller case.
    Ended(Ended),
    /// Every check it was to run has ended. It goes on for those that are red.
    Checked,
    /// How a red check came to be so.
    Told(Story),
    /// The same check again, with the edits that mend it.
    Mended(Ended),
    Covered(Coverage),
    /// The calls at the edges of a declaration, or why there are none.
    Pinned(Result<Edges, String>),
    /// The bodies for a hole, or why nobody could look for one.
    Filled(Result<Box<Filled>, String>),
}

#[derive(Default)]
struct Shared {
    news: Mutex<Vec<News>>,
    /// No news comes after those that are there.
    over: AtomicBool,
    stop: AtomicBool,
}

/// Where the work tells what it finds, and hears that nobody wants more.
struct Desk {
    shared: Arc<Shared>,
    tell: Sender<Option<String>>,
}

impl Desk {
    fn put(&self, news: News) {
        self.shared.news.lock().unwrap_or_else(PoisonError::into_inner).push(news);
    }

    fn say(&self, news: News) {
        self.put(news);
        self.ring();
    }

    fn ring(&self) {
        // The server may have ended.
        let _ = self.tell.send(Some(format!(r#"{{"method":"{NEWS}"}}"#)));
    }

    fn is_unwanted(&self) -> bool {
        self.shared.stop.load(Ordering::Relaxed)
    }
}

impl Run {
    fn begin(tell: Sender<Option<String>>, work: impl Fn(&Desk) + Send + Sync + 'static) -> Run {
        let shared = Arc::new(Shared::default());
        let desk = Desk { shared: Arc::clone(&shared), tell };
        std::thread::spawn(move || {
            with_stack(|| work(&desk));
            desk.shared.over.store(true, Ordering::Release);
            desk.ring();
        });
        Run(shared)
    }

    /// Run these checks of the program that `project` is, and then find out more about the red ones: how each came to
    /// be so, and which edits mend it.
    pub(crate) fn checks(
        project: Project,
        program: Arc<Loaded<Checked>>,
        chosen: Vec<Check>,
        store: Arc<Store>,
        tell: Sender<Option<String>>,
    ) -> Run {
        Run::begin(tell, move |desk| {
            let config = Config::default();
            let mut runs = Runs::new(&program.program, program.index(), config, &store);
            let mut results: Vec<Option<CheckResult>> = chosen.iter().map(|_| None).collect();
            let mut said = Instant::now();
            runs.each(&chosen, &|| desk.is_unwanted(), &mut |at, heard| {
                let ended = match heard {
                    Heard::Broke(broke) => {
                        desk.say(News::Ended(Ended::red(&program.program.prog, chosen[at], broke)));
                        said = Instant::now();
                        return;
                    }
                    Heard::Ended(ended) => ended,
                };
                // A guess at what mends it is an edit to offer once it was tried.
                let mut shown = Ended::of(&ended);
                shown.diag.as_mut().and_then(Diag::take_guess);
                desk.put(News::Ended(shown));
                if ended.diag.is_some() || said.elapsed() > BREATH {
                    desk.ring();
                    said = Instant::now();
                }
                results[at] = Some(ended);
            });
            if desk.is_unwanted() {
                return;
            }
            let mut results: Vec<CheckResult> = results.into_iter().flatten().collect();
            desk.say(News::Checked);
            for (check, _) in chosen.iter().zip(&results).filter(|(_, r)| r.status == Status::Fail) {
                if desk.is_unwanted() {
                    return;
                }
                desk.say(News::Told(told(&program, *check, config)));
            }
            if desk.is_unwanted() {
                return;
            }
            repair(&project, &program, &mut results, Among::All, config, &store, &|| desk.is_unwanted());
            let has_more = |d: &Diag| !d.fixes.is_empty() || d.guess().is_some();
            let mended = results.iter().filter(|r| r.diag.as_ref().is_some_and(has_more));
            mended.for_each(|r| desk.put(News::Mended(Ended::of(r))));
        })
    }

    /// Run every check, whatever is known of it, and find out where none of them went.
    pub(crate) fn coverage(program: Arc<Loaded<Checked>>, tell: Sender<Option<String>>) -> Run {
        Run::begin(tell, move |desk| {
            let all = checks(&program.program.prog);
            desk.put(News::Covered(covered(&program.program, &all, Config::default()).1));
        })
    }

    /// Look for the calls at the edges of a declaration.
    pub(crate) fn edges(program: Arc<Loaded<Checked>>, decl: String, tell: Sender<Option<String>>) -> Run {
        Run::begin(tell, move |desk| {
            let found = program.program.prog.find_decl(&decl).map_err(|_| format!("nothing is called {decl}"));
            desk.put(News::Pinned(found.and_then(|d| edges(&program, d, Config::default()))));
        })
    }

    /// Look for bodies for the hole `name` of the program that `project` is.
    pub(crate) fn fill(
        project: Project,
        program: Arc<Loaded<Checked>>,
        name: String,
        store: Arc<Store>,
        tell: Sender<Option<String>>,
    ) -> Run {
        Run::begin(tell, move |desk| {
            let tries = Tries { stops: &|| desk.is_unwanted(), ..Tries::default() };
            let found = fill(&project, &Overlay::new(), &program, Some(&name), tries, &store);
            desk.put(News::Filled(found.map(Box::new)));
        })
    }

    /// What it has found since this was last asked, and whether that is the last of it.
    pub(crate) fn news(&self) -> (Vec<News>, bool) {
        // Asked first: what is found before the end is there when the end is.
        let over = self.0.over.load(Ordering::Acquire);
        (std::mem::take(&mut *self.0.news.lock().unwrap_or_else(PoisonError::into_inner)), over)
    }
}

impl Ended {
    fn of(result: &CheckResult) -> Ended {
        let row = result.name.strip_prefix(&result.decl).and_then(|row| row.strip_prefix(" case["));
        Ended {
            decl: result.decl.clone(),
            row: row.and_then(|row| row.strip_suffix(']')?.parse().ok()),
            name: result.name.clone(),
            status: result.status,
            evidence: result.evidence.to_string(),
            diag: result.diag.clone(),
        }
    }

    /// Of one that is red, and has not ended: the same check again follows.
    fn red(prog: &Program, check: Check, broke: Broke) -> Ended {
        Ended {
            decl: prog.qualified(prog.info(check.decl())),
            row: None,
            name: check.name(prog),
            status: Status::Fail,
            diag: Some(broke.diag.with_note(format!("{}: a smaller case is looked for", broke.on))),
            evidence: broke.on,
        }
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        self.0.stop.store(true, Ordering::Relaxed);
    }
}
