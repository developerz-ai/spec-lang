//! What is known of a project: the program when it last loaded, what is wrong now, how its checks do.

use crate::checks::{Ended, News, Run};
use crate::diagnose::{Found, found, found_by};
use spec_lang_cache::Store;
use spec_lang_diag::Diag;
use spec_lang_ir::Program;
use spec_lang_testing::{Check, Coverage, checks, checks_of};
use spec_lang_types::{Checked, Typed, infer};
use spec_lang_verbs::edges::Edges;
use spec_lang_verbs::fill::Filled;
use spec_lang_verbs::story::Story;
use spec_lang_verbs::{Loaded, Overlay, Project, Stopped};
use spec_lang_wire::Object;
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::Sender;

/// What is known of a project.
#[derive(Default)]
pub(crate) struct State {
    /// The files as they were read, and what the editor has instead.
    pub(crate) read: Option<(Project, Overlay)>,
    /// The program when it last loaded.
    pub(crate) program: Option<Known>,
    /// That is the program of these texts, and it checks.
    sound: bool,
    /// What is wrong now, by the path of the file it is in.
    pub(crate) found: Vec<Found>,
    /// The work on this program that goes on beside the server, and what of it are checks.
    runs: Vec<Run>,
    checking: Option<Run>,
    /// The checks that were asked for have not all ended.
    pub(crate) is_checking: bool,
    /// How the checks ended that were run on these texts, by the whole name of their declaration.
    pub(crate) ended: BTreeMap<String, Vec<Ended>>,
    /// How the red ones of them came to be so, by the name of the check.
    pub(crate) stories: BTreeMap<String, Story>,
    /// The bodies that somebody had looked for, by the name of their hole.
    pub(crate) filled: BTreeMap<String, Filled>,
    /// What somebody asked for and has not been told yet.
    answers: Vec<Answer>,
    /// The texts have changed since all of this was found.
    stale: bool,
    /// Run the checks once the program is known.
    test: bool,
    say: Say,
    /// The files whose diagnostics the editor shows.
    shown: BTreeSet<PathBuf>,
}

/// What was found out for somebody who asked with a command.
pub(crate) enum Answer {
    Coverage(Coverage),
    Edges(Result<Edges, String>),
    /// What came of looking for a body, in a line.
    Filled(String),
}

/// Whether the editor knows what was found.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Say {
    #[default]
    Nothing,
    /// Once the checks are run: until then what the last ones found stays shown. Only where the text alone gives what it
    /// gave before.
    WhenDone,
    Now,
}

pub(crate) enum Known {
    /// It checks.
    Checked(Arc<Loaded<Checked>>),
    /// Its types are worked out when they are first asked for: those of a program with mistakes are of the rest.
    Unchecked(Loaded, OnceCell<Typed>),
}

impl Known {
    fn unchecked(loaded: Loaded) -> Known {
        Known::Unchecked(loaded, OnceCell::new())
    }

    pub(crate) fn program(&self) -> &Program {
        match self {
            Known::Checked(loaded) => &loaded.program.prog,
            Known::Unchecked(loaded, _) => &loaded.program,
        }
    }

    pub(crate) fn typed(&self) -> &Typed {
        match self {
            Known::Checked(loaded) => &loaded.program.typed,
            Known::Unchecked(loaded, typed) => typed.get_or_init(|| infer(&loaded.program).0),
        }
    }
}

impl State {
    /// What was found out by running it, and what is on its way, is of the program before.
    fn forget(&mut self) {
        (self.checking, self.is_checking) = (None, false);
        self.runs.clear();
        self.ended.clear();
        self.stories.clear();
        self.filled.clear();
    }

    /// The program of the texts as they are.
    pub(crate) fn sound(&self) -> Result<&Arc<Loaded<Checked>>, String> {
        match &self.program {
            Some(Known::Checked(loaded)) if self.sound => Ok(loaded),
            _ => Err("the program has errors, and no check runs before they are mended".into()),
        }
    }

    /// Run these checks. Those that ran before make room.
    fn check(&mut self, chosen: Vec<Check>, store: &Arc<Store>, tell: &Sender<Option<String>>) -> Result<(), String> {
        let loaded = Arc::clone(self.sound()?);
        let (project, unwritten) = self.read.as_ref().ok_or("the project cannot be read")?;
        let project = project.with(unwritten)?;
        self.checking = Some(Run::checks(project, loaded, chosen, Arc::clone(store), tell.clone()));
        self.is_checking = true;
        self.say = Say::WhenDone;
        Ok(())
    }

    /// Run the checks that stand on some declarations, or all of them where none is named. While all are being run
    /// nothing is begun: the answer is on its way.
    pub(crate) fn run_checks(
        &mut self,
        decls: &[&str],
        store: &Arc<Store>,
        tell: &Sender<Option<String>>,
    ) -> Result<(), String> {
        let p = &self.sound()?.program.prog;
        let of =
            |decl: &&str| p.find_decl(decl).map(|d| checks_of(p, d)).map_err(|_| format!("nothing is called {decl}"));
        let chosen: Vec<Check> = match decls {
            [] => checks(p),
            some => some.iter().map(of).collect::<Result<Vec<_>, _>>()?.concat(),
        };
        if self.is_checking {
            return Ok(());
        }
        let is_chosen = |decl: &str| decls.is_empty() || decls.contains(&decl);
        self.ended.retain(|decl, _| !is_chosen(decl));
        self.found.retain(|f| f.check_of.as_deref().is_none_or(|decl| !is_chosen(decl)));
        self.check(chosen, store, tell)
    }

    /// Begin other work on the program beside the server.
    pub(crate) fn begin(&mut self, work: impl FnOnce(Arc<Loaded<Checked>>) -> Run) -> Result<(), String> {
        let run = work(Arc::clone(self.sound()?));
        self.runs.push(run);
        Ok(())
    }

    /// Look for bodies for the hole `name`. The answer comes later, and stays until the texts change.
    pub(crate) fn run_fill(
        &mut self,
        name: &str,
        store: &Arc<Store>,
        tell: &Sender<Option<String>>,
    ) -> Result<(), String> {
        let (project, unwritten) = self.read.as_ref().ok_or("the project cannot be read")?;
        let project = project.with(unwritten)?;
        self.begin(|loaded| Run::fill(project, loaded, name.to_string(), Arc::clone(store), tell.clone()))
    }

    pub(crate) fn answers(&mut self) -> Vec<Answer> {
        std::mem::take(&mut self.answers)
    }

    /// The texts have changed. `test`: the checks are run once the program is known.
    pub(crate) fn change(&mut self, test: bool) {
        self.stale = true;
        self.test |= test;
        self.forget();
    }

    pub(crate) fn is_stale(&self) -> bool {
        self.stale
    }

    /// Whether the editor is to be told something.
    pub(crate) fn is_due(&self) -> bool {
        self.say == Say::Now || self.say == Say::WhenDone && !self.is_checking
    }

    /// Read the project in `dir` again, with what the editor has instead of the files.
    pub(crate) fn look(&mut self, dir: &Path, unwritten: Overlay, store: &Arc<Store>, tell: &Sender<Option<String>>) {
        (self.stale, self.sound) = (false, false);
        let is_new = self.read.is_none();
        let before: Vec<Object> = self.of_the_text().cloned().collect();
        self.found.clear();
        self.forget();
        let project = match Project::open(dir) {
            Ok(project) => project,
            Err(stopped) => {
                self.found = stopped.errors().iter().map(|d| Found::nowhere(d.clone())).collect();
                self.read = None;
                self.say = Say::Now;
                return;
            }
        };
        let see = |errors: &[Diag], sources: &_| errors.iter().flat_map(|d| found(&project, sources, d)).collect();
        match project.check(&unwritten) {
            Ok(loaded) => {
                let p = &loaded.program.prog;
                self.found = see(&spec_lang_check::lint(p, &loaded.program.typed), &p.sources);
                self.program = Some(Known::Checked(Arc::new(loaded)));
                self.sound = true;
            }
            Err(Stopped::Checking { loaded, errors }) => {
                self.found = see(&errors, &loaded.program.sources);
                self.program = Some(Known::unchecked(loaded));
            }
            Err(Stopped::Loading { errors, sources, .. }) => {
                self.found = see(&errors, &sources);
                // The first text an editor has may be one that does not load: what is on disk may.
                if self.program.is_none() {
                    self.program = project.load(&Overlay::new()).ok().map(Known::unchecked);
                }
            }
        }
        self.read = Some((project, unwritten));
        if self.sound
            && std::mem::take(&mut self.test)
            && let Err(why) = self.run_checks(&[], store, tell)
        {
            self.found.push(Found::nowhere(Diag::load(why)));
        }
        // Nobody waits for the checks to see a mistake in the text.
        let is_as_before = !is_new && self.of_the_text().eq(&before);
        self.say = if is_as_before { Say::WhenDone } else { Say::Now };
    }

    /// The diagnostics that no check gave.
    fn of_the_text(&self) -> impl Iterator<Item = &Object> {
        self.found.iter().filter(|f| f.check_of.is_none()).map(|f| &f.diagnostic)
    }

    /// What is wrong in each of the `open` files, in those that have something, and in those that had when this was
    /// last asked. The editor is told.
    pub(crate) fn wrong(&mut self, open: BTreeSet<PathBuf>) -> Vec<(PathBuf, Vec<&Found>)> {
        self.say = Say::Nothing;
        // What is about no text is shown where somebody looks.
        let somewhere = open.first().cloned();
        let mut files: BTreeMap<PathBuf, Vec<&Found>> = open.into_iter().map(|path| (path, Vec::new())).collect();
        for f in &self.found {
            if let Some(path) = f.path.clone().or_else(|| somewhere.clone()) {
                files.entry(path).or_default().push(f);
            }
        }
        // Behind those of the text what the checks found, by its place: they end in any order.
        files.values_mut().for_each(|all| all.sort_by_key(|f| f.check_of.as_ref().and(f.span).map(|at| at.lo)));
        let now: BTreeSet<PathBuf> = files.iter().filter(|(_, f)| !f.is_empty()).map(|(p, _)| p.clone()).collect();
        for path in std::mem::replace(&mut self.shown, now) {
            files.entry(path).or_default();
        }
        files.into_iter().collect()
    }

    /// Take what the work beside the server has found.
    pub(crate) fn hear(&mut self) {
        let mut heard = Vec::new();
        let mut hear = |run: &Run| {
            let (news, over) = run.news();
            heard.extend(news);
            !over
        };
        self.checking = self.checking.take().filter(&mut hear);
        self.runs.retain(&mut hear);
        for news in heard {
            if self.take(news) {
                self.say = Say::Now;
            }
        }
    }

    /// Take a piece of news; true when the editor is to be told at once.
    fn take(&mut self, news: News) -> bool {
        match news {
            News::Ended(ended) => {
                let name = Some(&ended.name);
                self.found.retain(|f| f.check.as_ref() != name);
                if let (Some(Known::Checked(loaded)), Some((project, _))) = (&self.program, &self.read) {
                    self.found.extend(found_by(project, &loaded.program.prog, &ended));
                }
                let all = self.ended.entry(ended.decl.clone()).or_default();
                all.retain(|e| e.name != ended.name);
                all.push(ended);
                true
            }
            News::Checked => {
                self.is_checking = false;
                true
            }
            News::Told(story) => {
                self.stories.insert(story.check.clone(), story);
                false
            }
            News::Mended(ended) => {
                if let (Some(Known::Checked(loaded)), Some((project, _))) = (&self.program, &self.read)
                    && let Some(found) = found_by(project, &loaded.program.prog, &ended)
                    && let Some(known) = self.found.iter_mut().find(|f| f.check == found.check)
                {
                    *known = found;
                }
                false
            }
            News::Covered(coverage) => {
                self.answers.push(Answer::Coverage(coverage));
                false
            }
            News::Pinned(edges) => {
                self.answers.push(Answer::Edges(edges));
                false
            }
            News::Filled(found) => {
                self.answers.push(Answer::Filled(match found {
                    Ok(filled) => {
                        let said = filled.summary();
                        self.filled.insert(filled.hole.name.clone(), *filled);
                        said
                    }
                    Err(why) => why,
                }));
                false
            }
        }
    }
}
