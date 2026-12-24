//! A series of edits that is not on disk yet: each is made on what the ones before it left, any of the last can be
//! taken back, and all of them are written together.
//!
//! A session goes by the files as they were when it changed them. When one is another now, somebody else wrote it, so
//! the edits are made once more on the files as they are, each only if what it changes still says what it said; else
//! the session waits for its author ([`Session::refresh`]).

use crate::again::{Fingerprint, help};
use crate::edit::tree::{Found, Tree};
use crate::edit::{Came, Change, Current, Edited, Request, edit, propose, written};
use crate::repair::{Among, repair};
use crate::reply::{Diagnostics, Reply};
use crate::{Overlay, Project};
use spec_lang_cache::Store;
use spec_lang_diag::{Diag, Severity};
use spec_lang_ident::Handle;
use spec_lang_syntax::SourceMap;
use spec_lang_testing::Config;
use spec_lang_wire::{Json, Object};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

/// How many edits in a row may end with the same error before the reply says that they do.
const SAME: u32 = 2;

#[derive(Debug, Default)]
pub struct Session {
    /// What its author calls it; `None` for one that ends with its first request.
    name: Option<String>,
    steps: Vec<Step>,
    /// The files it changes, as they were on disk when it did.
    went_by: BTreeMap<PathBuf, Option<String>>,
    /// The declarations its author has read, and the handles of what they read.
    seen: BTreeMap<String, Handle>,
    /// The errors its last edit ended with, and how many edits in a row did.
    errors: BTreeMap<Fingerprint, u32>,
    /// The codes whose lesson its author has.
    taught: BTreeSet<String>,
}

/// One request that was carried out.
#[derive(Debug)]
struct Step {
    request: Request,
    /// The handles of what it changed, before it did.
    on: BTreeMap<String, Handle>,
    /// All that is not on disk after it.
    unwritten: Overlay,
}

/// What somebody asks of a session, in the order it is done.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Asked {
    /// Take back so many of the last requests.
    pub undo: usize,
    pub request: Option<Request>,
    /// Write everything, when the program checks.
    pub write: bool,
}

impl Session {
    pub fn new(name: Option<String>) -> Session {
        Session { name, ..Session::default() }
    }

    /// All that is not on disk.
    pub fn unwritten(&self) -> Overlay {
        self.steps.last().map(|s| s.unwritten.clone()).unwrap_or_default()
    }

    /// The author has read a declaration. An edit of it is refused once it says something else.
    pub fn saw(&mut self, decl: &str, handle: Handle) {
        self.seen.insert(decl.to_string(), handle);
    }

    /// Do what is asked, and say what came of it.
    pub fn ask(&mut self, project: &mut Project, asked: &Asked, config: Config, store: &Store) -> Reply {
        self.undo(project, asked.undo);
        let rebased = match self.refresh(project, "edit") {
            Ok(rebased) => rebased,
            Err(reply) => return self.finish(*reply, false),
        };
        let mut reply = match &asked.request {
            None => self.stand(project),
            Some(request) => {
                // What mends one error of several is worth keeping, though the program does not check yet.
                let mends = !request.rewrites.is_empty() && project.check(&self.unwritten()).is_err();
                let edited = self.edit(project, request, config, store);
                if asked.write && (edited.accepted() || mends && !matches!(edited.came, Came::Refused(_))) {
                    match self.write(project) {
                        Ok(()) => edited.reply(true.into()),
                        Err(why) => Reply::lost("edit", &why),
                    }
                } else {
                    edited.reply(false.into())
                }
            }
        };
        if asked.write && asked.request.is_none() && reply.ok {
            reply = match self.write(project) {
                Ok(()) => reply.with("written", true),
                Err(why) => Reply::lost("edit", &why),
            };
        }
        self.finish(reply, rebased)
    }

    /// Take back the last `count` requests. What the author knew of a declaration they know after it.
    fn undo(&mut self, project: &Project, count: usize) {
        let old = Tree::of(&project.texts(&self.unwritten()));
        self.steps.truncate(self.steps.len().saturating_sub(count));
        let new = Tree::of(&project.texts(&self.unwritten()));
        self.know(&old, &new, |name| name.to_string());
    }

    /// Whether the program checks as the session has it.
    fn stand(&self, project: &Project) -> Reply {
        let reply = match project.check(&self.unwritten()) {
            Ok(loaded) => Reply::about(&loaded, "edit", true, Object::new(), Diagnostics::default()),
            Err(stopped) => stopped.reply("edit"),
        };
        reply.with("written", false)
    }

    /// Say in `reply` how the session stands, and leave out what its author was told before.
    pub fn finish(&mut self, mut reply: Reply, rebased: bool) -> Reply {
        let Some(name) = &self.name else { return reply };
        reply.diagnostics.teach_once(&mut self.taught);
        let files: Vec<String> = self.unwritten().keys().map(|p| p.display().to_string()).collect();
        let session = Object::new()
            .set("name", name)
            .set("edits", self.steps.len())
            .set("unwritten", files)
            .set_opt("rebased", rebased.then_some(true));
        reply.with("session", session)
    }

    fn edit(&mut self, project: &Project, request: &Request, config: Config, store: &Store) -> Edited {
        let before = self.unwritten();
        let old = Tree::of(&project.texts(&before));
        let mut request = request.clone();
        for e in &mut request.edits {
            if let (None, Ok(Found::Decl(at))) = (&e.base, old.find(&e.target)) {
                e.base = self.seen.get(&old.name(&at)).map(Handle::to_string);
            }
        }
        let mut edited = edit(project, &before, &request, config, store);
        self.count(&mut edited, project, config, store);
        match &edited.came {
            Came::Refused(refused) => {
                refused.current.iter().for_each(|c| self.saw(&c.decl, c.handle));
            }
            Came::Stopped { .. } | Came::Made(_) => {
                self.follow(&old, &Tree::of(&project.texts(&edited.unwritten)), &edited);
                self.push(project, Step { on: on(&old, &request), request, unwritten: edited.unwritten.clone() });
            }
        }
        edited
    }

    fn push(&mut self, project: &Project, step: Step) {
        for path in step.unwritten.keys() {
            self.went_by.entry(path.clone()).or_insert_with(|| project.disk(path));
        }
        self.steps.push(step);
    }

    /// What the author knew of a declaration they know after their own edit, whatever it is called now.
    fn follow(&mut self, old: &Tree, new: &Tree, edited: &Edited) {
        let changes = edited.changes();
        let called = |name: &str| {
            let moved = changes.moved.iter().find(|(from, _)| from == name);
            moved.map_or(name, |(_, to)| to).to_string()
        };
        self.know(old, new, called);
        changes.changed.iter().for_each(|c| self.saw(&c.decl, c.handle));
    }

    /// The author made `new` of `old`, in which each declaration is `called` something: they know it now if they knew
    /// it then.
    fn know(&mut self, old: &Tree, new: &Tree, called: impl Fn(&str) -> String) {
        for (name, had) in std::mem::take(&mut self.seen) {
            let known = old.text(&name).is_some_and(|text| written(text) == had);
            let now = called(&name);
            match new.text(&now) {
                Some(text) if known => self.saw(&now, written(text)),
                Some(_) => self.saw(&now, had),
                None => {}
            }
        }
    }

    /// Say with each error how many edits in a row ended with it, and with that of a check what helps then.
    fn count(&mut self, edited: &mut Edited, project: &Project, config: Config, store: &Store) {
        let last = std::mem::take(&mut self.errors);
        let times = |d: &Diag| last.get(&Fingerprint::of(d)).map_or(1, |n| n + 1);
        if let (Came::Made(made), Ok(project)) = (&mut edited.came, project.with(&edited.unwritten)) {
            let checks = &mut made.rerun.affected;
            // The edit itself was looked at only where it changed something.
            if checks.iter().filter_map(|c| c.diag.as_ref()).any(|d| times(d) >= SAME && d.fixes.is_empty()) {
                repair(&project, &made.loaded, checks, Among::All, config, store, &|| false);
            }
            for red in checks {
                if let Some(times) = red.diag.as_ref().map(times).filter(|n| *n >= SAME) {
                    help(&project, &made.loaded, red, times, config, store);
                }
            }
        }
        for d in edited.found_mut().filter(|d| d.severity != Severity::Warning) {
            let (what, times) = (Fingerprint::of(d), times(d));
            if times >= SAME {
                d.notes.push(format!(
                    "{times} edits in a row end with this: its cause may be elsewhere, and `undo` takes edits back"
                ));
            }
            self.errors.insert(what, times);
        }
    }

    /// Make the edits again when a file they changed is another one on disk now. True when that was so; the error is
    /// the reply that says which edit no longer stands, and then nothing has changed.
    pub fn refresh(&mut self, project: &Project, verb: &'static str) -> Result<bool, Box<Reply>> {
        let paths = self.unwritten();
        self.went_by.retain(|path, _| paths.contains_key(path));
        if self.went_by.iter().all(|(path, text)| project.disk(path) == *text) {
            return Ok(false);
        }
        let mut made = Vec::new();
        let mut unwritten = Overlay::new();
        for (i, step) in self.steps.iter().enumerate() {
            let tree = Tree::of(&project.texts(&unwritten));
            let now = on(&tree, &step.request);
            let other = step.on.iter().find(|(name, had)| now.get(*name) != Some(had));
            let proposal = propose(project, &unwritten, &step.request);
            unwritten = match (other, proposal) {
                (None, Ok(proposal)) => proposal.edits,
                (other, proposal) => {
                    let last = self.steps.len() - i;
                    let why = format!(
                        "somebody else wrote what edit {} of this session changed: `undo` {last} and make it on the text as it is",
                        i + 1
                    );
                    let mut d = Diag::new(Severity::Error, "E-STALE", why);
                    d.decl = other.map(|(name, _)| name.clone());
                    if let Err(refused) = proposal {
                        d.notes.extend(refused.errors.iter().map(ToString::to_string));
                    }
                    let current = other.and_then(|(name, _)| Current::named(&tree, name));
                    return Err(Box::new(stale(verb, &d, current)));
                }
            };
            made.push(unwritten.clone());
        }
        for (step, unwritten) in self.steps.iter_mut().zip(made) {
            step.unwritten = unwritten;
        }
        self.went_by = self.unwritten().keys().map(|path| (path.clone(), project.disk(path))).collect();
        Ok(true)
    }

    fn write(&mut self, project: &mut Project) -> Result<(), Diag> {
        project.commit(&self.unwritten())?;
        self.steps.clear();
        self.went_by.clear();
        Ok(())
    }
}

/// The handles of what `request` changes in `tree`: declarations, and modules it takes whole.
fn on(tree: &Tree, request: &Request) -> BTreeMap<String, Handle> {
    let handle = |e: &crate::edit::Edit| match tree.find(&e.target).ok()? {
        Found::Decl(at) => {
            let name = tree.name(&at);
            let text = tree.text(&name)?;
            Some((name, written(text)))
        }
        Found::Module(m) => {
            let whole = matches!(e.change, Change::Replace { at: None, .. } | Change::Remove { at: None });
            let file = tree.files.get(m).filter(|_| whole)?;
            Some((file.module.clone(), written(&file.text)))
        }
    };
    request.edits.iter().filter_map(handle).collect()
}

fn stale(verb: &'static str, why: &Diag, current: Option<Current>) -> Reply {
    let diagnostics = Diagnostics::of(std::slice::from_ref(why), &SourceMap::new());
    let current: Option<Json> = current.map(|c| [c.json()].into_iter().collect());
    let result = Object::new().set("written", false).set_opt("current", current);
    Reply { verb, ok: false, program: None, result, diagnostics }
}
