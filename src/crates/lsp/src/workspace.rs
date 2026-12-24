//! The open documents and the projects they belong to.

use crate::checks::Run;
use crate::diagnose::Found;
use crate::place::Same;
use crate::state::{Answer, State};
use crate::uri;
use crate::view::{Here, Now, View, file_at};
use spec_lang_cache::Store;
use spec_lang_ir::Program;
use spec_lang_ledger::Lock;
use spec_lang_syntax::Span;
use spec_lang_verbs::Project;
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
    /// A program has been read since the editor was last told.
    looked: bool,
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
    pub(crate) dir: PathBuf,
}

impl Workspace {
    pub(crate) fn new(store: Store, tell: Sender<Option<String>>) -> Workspace {
        Workspace {
            docs: BTreeMap::new(),
            folders: Vec::new(),
            projects: BTreeMap::new(),
            store: Arc::new(store),
            looked: false,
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
        self.projects.entry(dir.to_path_buf()).or_default().change(test);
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

    /// The state of the project of an open document.
    fn state_of(&mut self, uri: &str) -> Result<&mut State, String> {
        let dir = self.doc(uri).map(|doc| doc.dir.clone()).ok_or("this file is not open")?;
        self.projects.get_mut(&dir).ok_or_else(|| "this file is in no project".into())
    }

    /// Run the checks that stand on some declarations, or all of them where none is named, on the texts the editor has.
    pub(crate) fn run_checks(&mut self, uri: &str, decls: &[&str]) -> Result<(), String> {
        let (store, tell) = (Arc::clone(&self.store), self.tell.clone());
        self.state_of(uri)?.run_checks(decls, &store, &tell)
    }

    /// Find out where no check goes. The answer comes later.
    pub(crate) fn run_coverage(&mut self, uri: &str) -> Result<(), String> {
        let tell = self.tell.clone();
        self.state_of(uri)?.begin(|loaded| Run::coverage(loaded, tell))
    }

    /// Look for the calls at the edges of a declaration. The answer comes later.
    pub(crate) fn run_edges(&mut self, uri: &str, decl: &str) -> Result<(), String> {
        let tell = self.tell.clone();
        self.state_of(uri)?.begin(|loaded| Run::edges(loaded, decl.to_string(), tell))
    }

    /// Look for bodies for a hole. The answer comes later.
    pub(crate) fn run_fill(&mut self, uri: &str, name: &str) -> Result<(), String> {
        let (store, tell) = (Arc::clone(&self.store), self.tell.clone());
        self.state_of(uri)?.run_fill(name, &store, &tell)
    }

    /// What was found out for those who asked, each with its project.
    pub(crate) fn answers(&mut self) -> Vec<(PathBuf, Answer)> {
        let of =
            |(dir, s): (&PathBuf, &mut State)| s.answers().into_iter().map(|a| (dir.clone(), a)).collect::<Vec<_>>();
        self.projects.iter_mut().flat_map(of).collect()
    }

    /// Look again at a project that has changed; false when none has.
    pub(crate) fn work(&mut self) -> bool {
        let stale = self.projects.iter().find(|(_, s)| s.is_stale()).map(|(dir, _)| dir.clone());
        stale.inspect(|dir| self.look(dir)).is_some()
    }

    /// Look at every project again that has changed: an answer is about the texts of now.
    pub(crate) fn catch_up(&mut self) {
        while self.work() {}
    }

    fn look(&mut self, dir: &Path) {
        let Some(state) = self.projects.get_mut(dir) else { return };
        let of_it = self.docs.iter().filter(|(_, doc)| doc.dir == dir);
        let unwritten = of_it
            .filter_map(|(path, doc)| Some((path.strip_prefix(dir).ok()?.to_path_buf(), Some(doc.text.clone()))))
            .collect();
        state.look(dir, unwritten, &self.store, &self.tell);
        self.looked = true;
    }

    /// Whether a program was read since this was last asked: what is drawn from one may be another then.
    pub(crate) fn has_looked(&mut self) -> bool {
        std::mem::take(&mut self.looked)
    }

    /// Take what the work beside the server has found.
    pub(crate) fn hear_of_checks(&mut self) {
        self.projects.values_mut().for_each(State::hear);
    }

    /// The projects of which the editor is to be told something.
    pub(crate) fn to_say(&self) -> Vec<PathBuf> {
        self.projects.iter().filter(|(_, s)| s.is_due()).map(|(dir, _)| dir.clone()).collect()
    }

    /// What is wrong in each file of a project: in the open ones, in those that have something, and in those that had
    /// when this was last asked.
    pub(crate) fn wrong(&mut self, dir: &Path) -> Vec<(PathBuf, Vec<&Found>)> {
        let Some(state) = self.projects.get_mut(dir) else { return Vec::new() };
        let open = self.docs.iter().filter(|(_, doc)| doc.dir == dir).map(|(path, _)| path.clone());
        state.wrong(open.collect())
    }

    pub(crate) fn state(&self, doc: &Doc) -> Option<&State> {
        self.project(&doc.dir)
    }

    pub(crate) fn project(&self, dir: &Path) -> Option<&State> {
        self.projects.get(dir)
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

    /// A document and all that is known of it.
    pub(crate) fn view(&self, uri: &str) -> Option<View<'_>> {
        let doc = self.doc(uri)?;
        View::of(doc, &uri::path(uri)?, self.state(doc)?)
    }

    /// The projects somebody has opened a file of, as they last loaded.
    pub(crate) fn programs(&self) -> impl Iterator<Item = (&Project, &Program)> {
        self.projects.values().filter_map(|s| Some((&s.read.as_ref()?.0, s.program.as_ref()?.program())))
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

/// `todo` of a line `use todo.board;`.
fn first_name_used(line: &str) -> Option<String> {
    let path = line.trim_start().strip_prefix("use ")?.trim();
    path.split(['.', ';', ' ']).next().filter(|name| !name.is_empty()).map(str::to_string)
}
