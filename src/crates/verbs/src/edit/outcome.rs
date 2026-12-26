//! What a request does to a program: which declarations are other ones now, which checks that touches, and what they
//! say. One reply has all of it, so that an author asks once.

use super::refused::{Current, Refused, error, written};
use super::request::Request;
use super::taken::{Taken, taken};
use super::tree::{At, Tree};
use super::{Proposal, propose};
use crate::repair::{Among, repair};
use crate::reply::{Diagnostics, Reply};
use crate::test::keys;
use crate::{Loaded, Overlay, Project, Stopped};
use spec_lang_cache::{Cost, Runs, Store};
use spec_lang_diag::Diag;
use spec_lang_ident::{Handle, Hash};
use spec_lang_ir::Program;
use spec_lang_ir::refs::world_reads;
use spec_lang_syntax::SourceMap;
use spec_lang_testing::{CheckResult, Config, Status, checks};
use spec_lang_types::{Checked, infer};
use spec_lang_wire::{Json, Object};
use spec_lang_world::stack::with_stack;
use std::borrow::Borrow;
use std::cell::LazyCell;
use std::collections::{BTreeMap, BTreeSet};

/// What became of a request.
#[derive(Debug)]
pub struct Edited {
    /// Everything that is not on disk after it. After a refused request it is what it was before.
    pub unwritten: Overlay,
    pub came: Came,
}

#[derive(Debug)]
pub enum Came {
    /// It asks for what cannot be done.
    Refused(Refused),
    /// The program it makes has errors.
    Stopped { stopped: Stopped, changes: Changes },
    /// The program it makes checks.
    Made(Made),
}

/// A program that checks after an edit.
#[derive(Debug)]
pub struct Made {
    pub loaded: Loaded<Checked>,
    pub changes: Changes,
    /// The warnings the program did not have before.
    pub warnings: Vec<Diag>,
    pub rerun: Rerun,
}

/// What the checks of a program say after an edit.
#[derive(Debug, Default)]
pub struct Rerun {
    /// Those whose result may be another one now.
    pub affected: Vec<CheckResult>,
    pub cost: Cost,
    /// Those that read nothing the edit changed: how many are known to pass, and how many nobody has run.
    pub others: Others,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Others {
    pub passed: u32,
    pub unknown: u32,
}

/// Declaration by declaration, what is different.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Changes {
    /// Those the request puts something in, and new ones.
    pub changed: Vec<Changed>,
    /// Name before, name now.
    pub moved: Vec<(String, String)>,
    pub removed: Vec<String>,
    /// Those that only follow: they call something by its new name.
    pub follow: Vec<String>,
    /// The arms that take a new variant of a sum without naming it.
    pub taken: Vec<Taken>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Changed {
    pub decl: String,
    pub handle: Handle,
    /// As it stands now, when the request changed a part of it: the author knows a text they wrote whole.
    pub text: Option<String>,
}

/// Make `request` on `project` with `unwritten`, and see what comes of it. Nothing is written to disk.
pub fn edit(project: &Project, unwritten: &Overlay, request: &Request, config: Config, store: &Store) -> Edited {
    let (edits, came) = match accept(project, unwritten, request, store) {
        Err(why) => (unwritten.clone(), Came::Refused(why)),
        Ok(Accepted { proposal, before, after: Err(stopped) }) => {
            let mut changes = Changes::between(project, unwritten, &proposal, request);
            if let Stopped::Checking { loaded, .. } = &stopped {
                changes.taken = taken_since(&before, loaded, request);
            }
            (proposal.edits, Came::Stopped { stopped, changes })
        }
        Ok(Accepted { proposal, before, after: Ok(loaded) }) => {
            let mut changes = Changes::between(project, unwritten, &proposal, request);
            changes.taken = taken_since(&before, &loaded, request);
            let mut rerun = with_stack(|| Rerun::of(before.as_ref().ok(), &loaded, config, store));
            if let Ok(project) = project.with(&proposal.edits) {
                let changed: Vec<String> = changes.changed.iter().map(|c| c.decl.clone()).collect();
                let among = Among::Changed(&changed);
                repair(&project, &loaded, &mut rerun.affected, among, config, store, &|| false);
            }
            let warnings = new_warnings(program_of(&before), &loaded.program);
            (proposal.edits, Came::Made(Made { loaded, changes, warnings, rerun }))
        }
    };
    Edited { unwritten: edits, came }
}

/// A request that could be made, and the program on both sides of it. None of its checks has run.
#[derive(Debug)]
pub struct Accepted {
    pub proposal: Proposal,
    pub before: Result<Loaded<Checked>, Stopped>,
    pub after: Result<Loaded<Checked>, Stopped>,
}

impl Accepted {
    /// What nobody gets written who only pointed at a place and may not see what else it does, as in an editor: a program
    /// that checked and would not any more, or one with mistakes in which a name would mean nothing, so that no edit could
    /// take it back.
    pub fn breaks(&self) -> Option<&Stopped> {
        match (&self.before, &self.after) {
            (Ok(_), Err(stopped)) | (Err(Stopped::Checking { .. }), Err(stopped @ Stopped::Loading { .. })) => {
                Some(stopped)
            }
            _ => None,
        }
    }
}

/// [`propose`], and nothing means something else after it but what the request names.
pub fn accept(project: &Project, unwritten: &Overlay, request: &Request, store: &Store) -> Result<Accepted, Refused> {
    accepted(project, unwritten, propose(project, unwritten, request)?, store)
}

/// The same of what is proposed already.
pub(crate) fn accepted(
    project: &Project,
    unwritten: &Overlay,
    proposal: Proposal,
    store: &Store,
) -> Result<Accepted, Refused> {
    let before = project.check_known(unwritten, store);
    let after = project.check_and_advise(&proposal.edits, Config::default(), store);
    // Every file on both sides is read for it, so only where something differs.
    let texts = LazyCell::new(|| [unwritten, &proposal.edits].map(|edits| words(&Tree::of(&project.texts(edits)))));
    let is_as_written = |was: &str, now: &str| {
        let [old, new] = &*texts;
        around(old, was) == around(new, now)
    };
    let strange = after.as_ref().ok().and_then(|a| match &before {
        Ok(b) => strange(b, a, &proposal, is_as_written),
        Err(Stopped::Checking { loaded: b, .. }) => strange(b, a, &proposal, is_as_written),
        Err(Stopped::Loading { .. }) => None,
    });
    strange.map_or(Ok(Accepted { proposal, before, after }), Err)
}

/// Each declaration as it stands in its file.
fn words(tree: &Tree) -> BTreeMap<String, String> {
    let text =
        |(at, name): (At, String)| Some((name, tree.files.get(at.file)?.slice(tree.decl(&at)?.span).to_string()));
    tree.decls().into_iter().filter_map(text).collect()
}

/// The words of a declaration; of a part that a use of a kind makes, those of the use.
fn around<'t>(texts: &'t BTreeMap<String, String>, mut name: &str) -> Option<&'t String> {
    loop {
        match texts.get(name) {
            Some(text) => return Some(text),
            None => name = name.rsplit_once('.')?.0,
        }
    }
}

/// A declaration that the request does not name means something else after it, and `is_as_written`, by its name before
/// and now: a new name can be one that others use already, for something of the language or of a library.
fn strange(
    before: &Loaded<impl Borrow<Program>>,
    after: &Loaded<Checked>,
    proposal: &Proposal,
    is_as_written: impl Fn(&str, &str) -> bool,
) -> Option<Refused> {
    let differs = |d: &&spec_lang_ident::DeclEntry| {
        let named = proposal.targets.contains(&d.name) || proposal.follow.contains(&d.name);
        // The hash of a word like `tasks` in `w.tasks` hangs on whether the program lowers.
        let unsure = before.names_states != after.names_states && !world_reads(&after.program.prog, d.r).is_empty();
        let old = before.index().by_id(&d.id).filter(|old| !named && !unsure && old.body != d.body);
        old.is_some_and(|old| is_as_written(&old.name, &d.name))
    };
    let d = after.index().decls.iter().find(differs)?;
    let why =
        format!("`{}` would mean something else: a word in it is a name this edit gives to another thing", d.name);
    Some(Refused::new(vec![error(&d.name, why)], SourceMap::new()))
}

impl Changes {
    fn between(project: &Project, unwritten: &Overlay, proposal: &Proposal, request: &Request) -> Changes {
        let (old, new) = (Tree::of(&project.texts(unwritten)), Tree::of(&project.texts(&proposal.edits)));
        let ids = |edits: &Overlay, tree: &Tree| -> BTreeMap<String, String> {
            // Both lock files were read once already.
            let moves = spec_lang_ident::Moves::new(project.lock(edits).unwrap_or_default().moves);
            tree.decls().into_iter().map(|(_, name)| (moves.id_of(&name), name)).collect()
        };
        let (was, now) = (ids(unwritten, &old), ids(&proposal.edits, &new));
        let (before, after) = (words(&old), words(&new));
        let wrote: Vec<String> = request.edits.iter().filter_map(|e| Some(e.change.with()?.to_string())).collect();
        let mut out = Changes::default();
        for (id, name) in &now {
            let Some(text) = after.get(name) else { continue };
            let earlier = was.get(id);
            if let Some(old_name) = earlier.filter(|n| *n != name) {
                out.moved.push((old_name.clone(), name.clone()));
            }
            if earlier.and_then(|n| before.get(n)) == Some(text) {
                continue;
            }
            if earlier.is_some() && !proposal.targets.contains(name) {
                out.follow.push(name.clone());
                continue;
            }
            let shown = proposal.reworded.contains(name) && !wrote.iter().any(|w| w.contains(text.as_str()));
            let text_now = shown.then(|| text.clone());
            out.changed.push(Changed { decl: name.clone(), handle: written(text), text: text_now });
        }
        out.removed = was.iter().filter(|(id, _)| !now.contains_key(*id)).map(|(_, name)| name.clone()).collect();
        out
    }

    fn json(&self) -> Object {
        let changed = |c: &Changed| {
            Object::new().set("decl", &c.decl).set("handle", c.handle.to_string()).set_opt("text", c.text.as_ref())
        };
        let moved = |(from, to): &(String, String)| Object::new().set("from", from).set("to", to);
        let some = |json: Json| Some(json).filter(|j| j.as_arr().is_some_and(|a| !a.is_empty()));
        Object::new()
            .set("changed", self.changed.iter().map(changed).collect::<Json>())
            .set_opt("moved", some(self.moved.iter().map(moved).collect()))
            .set_opt("removed", some((&self.removed).into()))
            .set_opt("follow", some((&self.follow).into()))
            .set_opt("taken", some(self.taken.iter().map(Taken::json).collect()))
    }
}

impl Rerun {
    /// `before` is `None` for a program that did not check: its checks have never run.
    fn of(before: Option<&Loaded<Checked>>, loaded: &Loaded<Checked>, config: Config, store: &Store) -> Rerun {
        let known: BTreeSet<Hash> = before.map(|b| keys(b, &config).into_values().collect()).unwrap_or_default();
        let now = keys(loaded, &config);
        let mut runs = Runs::new(&loaded.program, loaded.index(), config, store);
        let mut out = Rerun::default();
        for check in checks(&loaded.program.prog) {
            if now.get(&check).is_some_and(|key| known.contains(key)) {
                *(if runs.known(check).is_some() { &mut out.others.passed } else { &mut out.others.unknown }) += 1;
            } else {
                out.affected.push(runs.check(check));
            }
        }
        out.cost = runs.cost;
        out
    }

    pub fn count(&self, s: Status) -> usize {
        self.affected.iter().filter(|c| c.status == s).count()
    }

    /// None of the affected checks is red.
    pub fn green(&self) -> bool {
        self.affected.iter().all(|c| c.status == Status::Pass || c.blocked_by_foreign())
    }
}

/// The program, if its texts were one, whether or not it checks.
fn program_of(before: &Result<Loaded<Checked>, Stopped>) -> Option<&Program> {
    match before {
        Ok(b) => Some(&b.program.prog),
        Err(Stopped::Checking { loaded, .. }) => Some(&loaded.program),
        Err(Stopped::Loading { .. }) => None,
    }
}

/// The arms that take a variant the program did not have before, whether or not it checked then or does now.
fn taken_since(
    before: &Result<Loaded<Checked>, Stopped>,
    after: &Loaded<impl Borrow<Program>>,
    request: &Request,
) -> Vec<Taken> {
    match before {
        Ok(b) => taken(b, after, request),
        Err(Stopped::Checking { loaded, .. }) => taken(loaded, after, request),
        Err(Stopped::Loading { .. }) => Vec::new(),
    }
}

fn new_warnings(before: Option<&Program>, after: &Checked) -> Vec<Diag> {
    let old = before.map(|p| spec_lang_check::lint(p, &infer(p).0)).unwrap_or_default();
    let is_new = |d: &Diag| !old.iter().any(|o| (o.code, &o.message) == (d.code, &d.message));
    spec_lang_check::lint(&after.prog, &after.typed).into_iter().filter(is_new).collect()
}

impl Edited {
    /// The request was carried out, and the program checks.
    pub fn accepted(&self) -> bool {
        matches!(self.came, Came::Made(_))
    }

    /// The diagnostics, and the texts they point into.
    pub fn diagnostics(&self) -> (Vec<&Diag>, &SourceMap) {
        match &self.came {
            Came::Refused(r) => (r.errors.iter().collect(), &r.sources),
            Came::Stopped { stopped, .. } => (stopped.errors().iter().collect(), stopped.sources()),
            Came::Made(m) => {
                let found = m.rerun.affected.iter().filter_map(|c| c.diag.as_ref());
                (m.warnings.iter().chain(found).collect(), &m.loaded.program.prog.sources)
            }
        }
    }

    /// What is different; nothing in a request that was refused.
    pub fn changes(&self) -> Changes {
        match &self.came {
            Came::Refused(_) => Changes::default(),
            Came::Stopped { changes, .. } | Came::Made(Made { changes, .. }) => changes.clone(),
        }
    }

    /// Every diagnostic, to say more about it.
    pub(crate) fn found_mut(&mut self) -> Box<dyn Iterator<Item = &mut Diag> + '_> {
        match &mut self.came {
            Came::Refused(r) => Box::new(r.errors.iter_mut()),
            Came::Stopped { stopped, .. } => Box::new(stopped.errors_mut().iter_mut()),
            Came::Made(m) => {
                Box::new(m.warnings.iter_mut().chain(m.rerun.affected.iter_mut().filter_map(|c| c.diag.as_mut())))
            }
        }
    }

    /// The one answer to a request. `written` says where its program is: `disk`, a session, or nowhere.
    pub fn reply(&self, written: Json) -> Reply {
        let result = Object::new().set("written", written);
        match &self.came {
            Came::Refused(r) => {
                let current: Json = r.current.iter().map(Current::json).collect();
                let result = result.set_opt("current", (!r.current.is_empty()).then_some(current));
                let result = result.set_opt("instead", r.instead.as_ref().map(Request::json));
                let diagnostics = Diagnostics::of(&r.errors, &r.sources);
                Reply { verb: "edit", ok: false, program: None, result, diagnostics }
            }
            Came::Stopped { stopped, changes } => {
                let mut reply = stopped.reply("edit");
                let result = result.set("stage", stopped.stage().as_str());
                reply.result = changes.json().iter().fold(result, |o, (k, v)| o.set(k, v.clone()));
                reply
            }
            Came::Made(m) => {
                let sources = &m.loaded.program.prog.sources;
                let mut diagnostics = Diagnostics::of(&m.warnings, sources);
                let mut red = Vec::new();
                for c in m.rerun.affected.iter().filter(|c| c.status != Status::Pass) {
                    let found = c.diag.as_ref().map(|d| diagnostics.of_check(&c.name, d, sources));
                    let status = c.status.as_str().to_lowercase();
                    red.push(Object::new().set("check", &c.name).set("status", status).set_opt("diagnostic", found));
                }
                let others = Object::new().set("passed", m.rerun.others.passed).set("unknown", m.rerun.others.unknown);
                let checks = Object::new()
                    .set("affected", m.rerun.affected.len())
                    .set("passed", m.rerun.count(Status::Pass))
                    .set("failed", m.rerun.count(Status::Fail))
                    .set("blocked", m.rerun.count(Status::Blocked))
                    .set_opt("red", (!red.is_empty()).then(|| red.into_iter().collect::<Json>()))
                    .set("others", others);
                let result =
                    m.changes.json().iter().fold(result, |o, (k, v)| o.set(k, v.clone())).set("checks", checks);
                Reply::about(&m.loaded, "edit", m.rerun.green(), result, diagnostics)
            }
        }
    }
}
