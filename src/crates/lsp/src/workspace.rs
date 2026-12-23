//! The open documents and the projects they belong to.

use crate::checks::{Ended, Run};
use crate::diagnose::{Found, found, found_by};
use crate::place::Same;
use crate::uri;
use spec_lang_cache::Store;
use spec_lang_ir::Program;
use spec_lang_ledger::Lock;
use spec_lang_syntax::{FileId, Span};
use spec_lang_testing::{Check, checks, checks_of};
use spec_lang_types::Checked;
use spec_lang_verbs::{Loaded, Overlay, Project, Stopped};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::Sender;

pub(crate) struct Workspace {
    /// By the path of its file.
    docs: BTreeMap<PathBuf, Doc>,
    /// The directories the editor has open: no project is looked for above them.
    pub(crate) folders: Vec<PathBuf>,
    projects: BTreeMap<PathBuf, State>,
    store: Arc<Store>,
    /// Messages to the server itself.
    tell: Sender<Option<String>>,
}

/// A document as the editor has it.
pub(crate) struct Doc {
    /// What the editor calls it.
    pub(crate) uri: String,
    /// Its lines end as those the toolchain reads do.
    pub(crate) text: String,
    /// The directory of its project, or the file itself.
    dir: PathBuf,
}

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
    /// The checks of the program that are being run.
    pub(crate) run: Option<Run>,
    /// How the checks ended that were run on these texts, by the whole name of their declaration.
    pub(crate) ended: BTreeMap<String, Vec<Ended>>,
    /// The texts have changed since all of this was found.
    stale: bool,
    /// Run the checks once the program is known.
    test: bool,
    say: Say,
    /// The files whose diagnostics the editor shows.
    shown: BTreeSet<PathBuf>,
}

/// Whether the editor knows what was found.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Say {
    #[default]
    Nothing,
    /// Once the checks are run: until then what the last ones found stays shown.
    WhenDone,
    Now,
}

pub(crate) enum Known {
    /// It checks.
    Checked(Arc<Loaded<Checked>>),
    Unchecked(Loaded),
}

impl Known {
    pub(crate) fn program(&self) -> &Program {
        match self {
            Known::Checked(loaded) => &loaded.program.prog,
            Known::Unchecked(loaded) => &loaded.program,
        }
    }
}

/// A place in the program that a document's place is.
pub(crate) struct Here<'w> {
    pub(crate) state: &'w State,
    pub(crate) project: &'w Project,
    pub(crate) p: &'w Program,
    pub(crate) file: FileId,
    pub(crate) offset: u32,
}

/// The file and text a span of a program is in now, and the span there.
pub(crate) struct Now {
    pub(crate) uri: String,
    pub(crate) text: String,
    pub(crate) lo: u32,
    pub(crate) hi: u32,
}

impl Workspace {
    pub(crate) fn new(store: Store, tell: Sender<Option<String>>) -> Workspace {
        Workspace {
            docs: BTreeMap::new(),
            folders: Vec::new(),
            projects: BTreeMap::new(),
            store: Arc::new(store),
            tell,
        }
    }

    pub(crate) fn doc(&self, uri: &str) -> Option<&Doc> {
        self.docs.get(&uri::path(uri)?)
    }

    /// The document has this text now. `test`: its project's checks are run when nothing else is to do.
    pub(crate) fn set(&mut self, uri: &str, text: &str, test: bool) {
        let Some(path) = uri::path(uri) else { return };
        let dir = match self.docs.get(&path) {
            Some(doc) => doc.dir.clone(),
            None => self.dir_of(&path),
        };
        let doc = Doc { uri: uri.to_string(), text: text.replace("\r\n", "\n"), dir: dir.clone() };
        self.docs.insert(path, doc);
        self.look_again(&dir, test);
    }

    /// The document was saved, so its checks are run.
    pub(crate) fn saved(&mut self, uri: &str) {
        if let Some(dir) = self.doc(uri).map(|doc| doc.dir.clone()) {
            self.look_again(&dir, true);
        }
    }

    /// The editor has it no longer: the file is what counts.
    pub(crate) fn close(&mut self, uri: &str) {
        if let Some(doc) = uri::path(uri).and_then(|path| self.docs.remove(&path)) {
            self.look_again(&doc.dir, false);
        }
    }

    /// Files have changed on disk: somebody saved them.
    pub(crate) fn disk_changed(&mut self) {
        let dirs: Vec<PathBuf> = self.projects.keys().cloned().collect();
        dirs.iter().for_each(|dir| self.look_again(dir, true));
    }

    fn look_again(&mut self, dir: &Path, test: bool) {
        let state = self.projects.entry(dir.to_path_buf()).or_default();
        state.stale = true;
        state.test |= test;
        // What it would find is of the program before.
        state.run = None;
    }

    /// The directory of a file's project: the nearest that has a lock file; else the nearest from which the modules
    /// that the files beside it use are found; else its own.
    fn dir_of(&self, path: &Path) -> PathBuf {
        let Some(own) = path.parent() else { return path.to_path_buf() };
        let limit = self.folders.iter().filter(|f| own.starts_with(f)).min_by_key(|f| f.components().count());
        let above = || own.ancestors().take_while(|dir| limit.is_none_or(|limit| dir.starts_with(limit)));
        if let Some(dir) = above().find(|dir| dir.join(Lock::FILE).is_file()) {
            return dir.to_path_buf();
        }
        let files = std::fs::read_dir(own).into_iter().flatten().flatten().map(|e| e.path());
        let texts = files.filter(|p| p.extension().is_some_and(|x| x == "slg"));
        let used: BTreeSet<String> = texts
            .filter_map(|p| std::fs::read_to_string(p).ok())
            .flat_map(|text| text.lines().filter_map(first_name_used).collect::<Vec<_>>())
            .collect();
        let finds = |dir: &Path| {
            used.iter().filter(|name| dir.join(name).is_dir() || dir.join(format!("{name}.slg")).is_file()).count()
        };
        // Of equals the nearest.
        let best = above().take(8).map(|dir| (finds(dir), dir)).reduce(|a, b| if b.0 > a.0 { b } else { a });
        best.map_or(own, |(_, dir)| dir).to_path_buf()
    }

    /// Run the checks that stand on a declaration, on the texts the editor has. While all are being run nothing is
    /// begun: the answer is on its way.
    pub(crate) fn run_checks(&mut self, uri: &str, decl: &str) -> Result<(), String> {
        let dir = self.doc(uri).map(|doc| doc.dir.clone()).ok_or("this file is not open")?;
        let state = self.projects.get_mut(&dir).ok_or("this file is in no project")?;
        let (Some(Known::Checked(loaded)), true) = (&state.program, state.sound) else {
            return Err("the program has errors, and no check runs before they are mended".into());
        };
        let p = &loaded.program.prog;
        let chosen: Vec<Check> =
            p.find_decl(decl).map(|d| checks_of(p, d)).map_err(|_| format!("nothing is called {decl}"))?;
        if state.run.is_some() {
            return Ok(());
        }
        state.ended.remove(decl);
        state.found.retain(|f| f.check_of.as_deref() != Some(decl));
        state.run = Some(Run::start(Arc::clone(loaded), chosen, Arc::clone(&self.store), self.tell.clone()));
        state.say = Say::WhenDone;
        Ok(())
    }

    /// Look again at a project that has changed; false when none has.
    pub(crate) fn work(&mut self) -> bool {
        let stale = self.projects.iter().find(|(_, s)| s.stale).map(|(dir, _)| dir.clone());
        stale.inspect(|dir| self.look(dir)).is_some()
    }

    /// Take what the runs of checks have found.
    pub(crate) fn hear_of_checks(&mut self) {
        for state in self.projects.values_mut() {
            let Some((news, done)) = state.run.as_ref().map(Run::news) else { continue };
            if !news.is_empty() || done {
                state.say = Say::Now;
            }
            if let (Some(Known::Checked(loaded)), Some((project, _))) = (&state.program, &state.read) {
                state.found.extend(news.iter().filter_map(|ended| found_by(project, &loaded.program.prog, ended)));
            }
            for ended in news {
                state.ended.entry(ended.decl.clone()).or_default().push(ended);
            }
            if done {
                state.run = None;
            }
        }
    }

    /// The projects of which the editor is to be told something.
    pub(crate) fn to_say(&self) -> Vec<PathBuf> {
        let is_due = |s: &State| s.say == Say::Now || s.say == Say::WhenDone && s.run.is_none();
        self.projects.iter().filter(|(_, s)| is_due(s)).map(|(dir, _)| dir.clone()).collect()
    }

    fn look(&mut self, dir: &Path) {
        let Some(state) = self.projects.get_mut(dir) else { return };
        (state.stale, state.say) = (false, Say::WhenDone);
        state.found.clear();
        state.ended.clear();
        state.sound = false;
        let project = match Project::open(dir) {
            Ok(project) => project,
            Err(stopped) => {
                state.found = stopped.errors().iter().map(|d| Found::nowhere(d.clone())).collect();
                state.read = None;
                return;
            }
        };
        let of_it = self.docs.iter().filter(|(_, doc)| doc.dir == dir);
        let unwritten: Overlay = of_it
            .filter_map(|(path, doc)| Some((path.strip_prefix(dir).ok()?.to_path_buf(), Some(doc.text.clone()))))
            .collect();
        let see = |errors: &[_], sources: &_| errors.iter().flat_map(|d| found(&project, sources, d)).collect();
        match project.check(&unwritten) {
            Ok(loaded) => {
                let p = &loaded.program.prog;
                state.found = see(&spec_lang_check::lint(p, &loaded.program.typed), &p.sources);
                let loaded = Arc::new(loaded);
                if std::mem::take(&mut state.test) {
                    let all = checks(&loaded.program.prog);
                    state.run = Some(Run::start(Arc::clone(&loaded), all, Arc::clone(&self.store), self.tell.clone()));
                }
                state.program = Some(Known::Checked(loaded));
                state.sound = true;
            }
            Err(Stopped::Checking { loaded, errors }) => {
                state.found = see(&errors, &loaded.program.sources);
                state.program = Some(Known::Unchecked(loaded));
            }
            Err(Stopped::Loading { errors, sources, .. }) => {
                state.found = see(&errors, &sources);
                // The first text an editor has may be one that does not load: what is on disk may.
                if state.program.is_none() {
                    state.program = project.load(&Overlay::new()).ok().map(Known::Unchecked);
                }
            }
        }
        state.read = Some((project, unwritten));
    }

    /// What is wrong in each file of a project: in the open ones, in those that have something, and in those that had
    /// when this was last asked.
    pub(crate) fn wrong(&mut self, dir: &Path) -> Vec<(PathBuf, Vec<&Found>)> {
        let Some(state) = self.projects.get_mut(dir) else { return Vec::new() };
        state.say = Say::Nothing;
        // What is about no text is shown where somebody looks.
        let open = self.docs.iter().filter(|(_, doc)| doc.dir == dir).map(|(path, _)| (path.clone(), Vec::new()));
        let mut files: BTreeMap<PathBuf, Vec<&Found>> = open.collect();
        let somewhere = files.keys().next().cloned();
        for f in &state.found {
            if let Some(path) = f.path.clone().or_else(|| somewhere.clone()) {
                files.entry(path).or_default().push(f);
            }
        }
        let now: BTreeSet<PathBuf> = files.iter().filter(|(_, f)| !f.is_empty()).map(|(p, _)| p.clone()).collect();
        for path in std::mem::replace(&mut state.shown, now) {
            files.entry(path).or_default();
        }
        files.into_iter().collect()
    }

    /// Look at every project again that has changed: an answer is about the texts of now.
    pub(crate) fn catch_up(&mut self) {
        let stale = self.projects.iter().filter(|(_, s)| s.stale).map(|(dir, _)| dir.clone()).collect::<Vec<_>>();
        stale.iter().for_each(|dir| self.look(dir));
    }

    pub(crate) fn state(&self, doc: &Doc) -> Option<&State> {
        self.projects.get(&doc.dir)
    }

    /// Where byte `offset` of a document is in the program as it last loaded.
    pub(crate) fn here(&self, uri: &str, offset: u32) -> Option<Here<'_>> {
        let doc = self.doc(uri)?;
        let state = self.state(doc)?;
        let (project, _) = state.read.as_ref()?;
        let p = state.program.as_ref()?.program();
        let path = uri::path(uri)?;
        let file = file_at(p, &path)?;
        let old = &p.sources.get(file)?.text;
        let offset = Same::of(&doc.text, old).moved(offset, &doc.text, old)?;
        Some(Here { state, project, p, file, offset })
    }

    /// Where a span of the program is now; `None` where the text has changed since, and in what has no file.
    pub(crate) fn now(&self, p: &Program, span: Span) -> Option<Now> {
        let source = p.sources.get(span.file)?;
        let path = std::path::absolute(&source.path).ok()?;
        let Some(doc) = self.docs.get(&path) else {
            let uri = path.is_file().then(|| uri::uri(&path))?;
            return Some(Now { uri, text: source.text.clone(), lo: span.lo, hi: span.hi });
        };
        let same = Same::of(&source.text, &doc.text);
        let moved = |offset: u32| same.moved(offset, &source.text, &doc.text);
        Some(Now { uri: doc.uri.clone(), text: doc.text.clone(), lo: moved(span.lo)?, hi: moved(span.hi)? })
    }

    /// The text a file has now and what the editor calls it.
    pub(crate) fn text(&self, path: &Path) -> Option<(String, String)> {
        match self.docs.get(path) {
            Some(doc) => Some((doc.uri.clone(), doc.text.clone())),
            None => Some((uri::uri(path), std::fs::read_to_string(path).ok()?)),
        }
    }
}

/// The file of a program that was read from `path`.
pub(crate) fn file_at(p: &Program, path: &Path) -> Option<FileId> {
    let files = p.modules.iter().filter_map(|m| Some(m.ast.as_ref()?.span.file));
    files.into_iter().find(|f| p.sources.get(*f).is_some_and(|s| Path::new(&s.path) == path))
}

/// `todo` of a line `use todo.board;`.
fn first_name_used(line: &str) -> Option<String> {
    let path = line.trim_start().strip_prefix("use ")?.trim();
    path.split(['.', ';', ' ']).next().filter(|name| !name.is_empty()).map(str::to_string)
}
