//! What a request calls or places anew: done first, so that every text of the request is for the program with the new
//! names, and every target is found by its old one.

use super::refused::{Refused, error, texts};
use super::relocate::relocate;
use super::rename::{Named, bound, rename, strayed};
use super::request::{Change, Request};
use super::tree::{At, Found, Tree};
use super::{Files, Proposal};
use crate::{Loaded, Overlay, Project, Stopped};
use spec_lang_diag::Diag;
use spec_lang_ident::Moves;
use spec_lang_ir::NameTarget;
use spec_lang_ledger::Lock;
use spec_lang_syntax::SourceMap;
use std::collections::BTreeSet;
use std::path::PathBuf;

/// The program with its new names.
pub(super) struct Called {
    pub(super) edits: Overlay,
    pub(super) tree: Tree,
    /// The target of each edit, by the name it has now.
    pub(super) names: Vec<String>,
    /// The declarations that call a variant, a parameter or a field by its new name, by theirs.
    pub(super) follow: BTreeSet<String>,
}

/// The project when `what` is called `to`, which `before` declares at `place`: a file, and a byte of it.
pub(crate) fn give(
    project: &Project,
    unwritten: &Overlay,
    before: &Loaded,
    what: Named,
    place: Option<(PathBuf, u32)>,
    to: &str,
) -> Result<Proposal, Refused> {
    let mut called = Called::new(unwritten, Tree::of(&project.texts(unwritten)));
    let name = place.and_then(|(path, at)| called.tree.around(&path, at)).unwrap_or_default();
    called.names.push(name.clone());
    called.give(project, before, what, &name, to)?;
    let Called { edits, names, follow, .. } = called;
    Ok(Proposal { edits, targets: names.into_iter().collect(), reworded: BTreeSet::new(), follow })
}

pub(super) fn called(project: &Project, unwritten: &Overlay, tree: Tree, request: &Request) -> Result<Called, Refused> {
    let mut called = Called::new(unwritten, tree);
    // A target that is not found is an error of its edit, which says it.
    called.names = request.edits.iter().map(|e| called.whole(&e.target)).collect();
    let mut done = BTreeSet::new();
    for (i, e) in request.edits.iter().enumerate() {
        match &e.change {
            Change::Rename { at, to } => called.rename(project, request, i, at.as_deref(), to)?,
            // Those that go to one place go together: they may need each other there.
            Change::Move { to } if done.insert(to) => called.relocate(project, request, to)?,
            _ => {}
        }
    }
    Ok(called)
}

/// What each target is called now goes into the lock file, and nothing else changes: another tool gave the new names.
pub(super) fn noted(
    project: &Project,
    unwritten: &Overlay,
    tree: &Tree,
    request: &Request,
) -> Result<Proposal, Box<Diag>> {
    let mut moves =
        Moves::new(project.lock(unwritten).map_err(|why| Diag::load(format!("{}: {why}", Lock::FILE)))?.moves);
    let mut targets = BTreeSet::new();
    for e in &request.edits {
        let fail = |why: String| Err(Box::new(error(&e.target, why)));
        let Change::Renamed { to } = &e.change else {
            return fail("`renamed` changes the lock file alone: ask for this by itself".into());
        };
        if tree.decls().iter().any(|(_, name)| *name == e.target) {
            return fail(format!("`{}` is in the program: `rename` gives it another name", e.target));
        }
        if !e.target.contains('.') {
            return fail("what is gone is found by its whole name, `shop.refund`".into());
        }
        let now = match tree.find(to) {
            Ok(Found::Decl(at)) => tree.name(&at),
            Ok(Found::Module(_)) => return fail(format!("`{to}` is a module, and a declaration has another name")),
            Err(others) => return Err(Box::new(tree.unknown(to, &others))),
        };
        let first = moves.id_of(&now);
        if first != now {
            return fail(format!("`{now}` was `{first}` first, says {}", Lock::FILE));
        }
        moves.moved(&e.target, &now);
        targets.insert(now);
    }
    let mut edits = unwritten.clone();
    edits.insert(PathBuf::from(Lock::FILE), Some(lock_of(&moves).to_string()));
    Ok(Proposal { edits, targets, reworded: BTreeSet::new(), follow: BTreeSet::new() })
}

fn lock_of(moves: &Moves) -> Lock {
    Lock { moves: moves.iter().map(|(name, id)| (name.to_string(), id.to_string())).collect() }
}

/// A program without which no name can be followed.
fn stopped(why: Stopped) -> Refused {
    let errors = why.errors().to_vec();
    match why {
        Stopped::Loading { sources, .. } => Refused::new(errors, sources),
        Stopped::Checking { loaded, .. } => Refused::new(errors, loaded.program.sources),
    }
}

impl Called {
    fn new(unwritten: &Overlay, tree: Tree) -> Called {
        Called { edits: unwritten.clone(), tree, names: Vec::new(), follow: BTreeSet::new() }
    }

    /// Where edit `i` finds its target now.
    fn place(&self, request: &Request, i: usize) -> Result<At, Refused> {
        let name = &self.names[i];
        let why = match self.tree.find(name) {
            Ok(Found::Decl(place)) => return Ok(place),
            Ok(Found::Module(_)) => error(name, "a module is called like its file"),
            Err(others) => self.tree.unknown(name, &others),
        };
        Err(refused(request, why))
    }

    fn rename(
        &mut self,
        project: &Project,
        request: &Request,
        i: usize,
        at: Option<&str>,
        to: &str,
    ) -> Result<(), Refused> {
        self.place(request, i)?;
        let name = self.names[i].clone();
        let before = project.load(&self.edits).map_err(stopped)?;
        let what = meant(&before, &name, at).map_err(|why| refused(request, error(&name, why)))?;
        self.give(project, &before, what, &name, to).map_err(|why| Refused { sources: texts(request), ..why })
    }

    /// Call `what`, which is or stands in declaration `name`, `to` instead.
    pub(super) fn give(
        &mut self,
        project: &Project,
        before: &Loaded,
        what: Named,
        name: &str,
        to: &str,
    ) -> Result<(), Refused> {
        let fail = |why: String| Refused::new(vec![error(name, why)], SourceMap::new());
        let name = name.to_string();
        let (files, touched) = rename(project, before, what, to).map_err(fail)?;
        let new = match what {
            Named::Name(NameTarget::Decl(_)) => {
                format!("{}.{to}", name.rsplit_once('.').map_or("", |(outer, _)| outer))
            }
            _ => name.clone(),
        };
        let edits = self.with(project, files, &[(name.clone(), new.clone())]).map_err(fail)?;
        let after = project.load(&edits).map_err(stopped)?;
        if let Some(n) = strayed(&before.program, &after.program) {
            let p = &after.program;
            let (word, at) = (p.snippet(n.span), p.location(n.span));
            return Err(fail(format!("`{to}` is taken: `{word}` at {at} would mean something else")));
        }
        self.follow.extend(touched);
        self.now(project, edits, &[(name, new)]);
        Ok(())
    }

    /// Every target of `request` that goes to module `to`.
    fn relocate(&mut self, project: &Project, request: &Request, to: &str) -> Result<(), Refused> {
        let mut places = Vec::new();
        for (i, e) in request.edits.iter().enumerate() {
            if e.change == (Change::Move { to: to.to_string() }) {
                places.push(self.place(request, i)?);
            }
        }
        let before = project.load(&self.edits).map_err(stopped)?;
        let first = places.first().map(|at| self.tree.name(at)).unwrap_or_default();
        let fail = |why: String| refused(request, error(&first, why));
        let files = relocate(&before, &self.tree, &places, to).map_err(fail)?;
        let names = places.iter().map(|at| self.tree.name(at));
        let new =
            names.map(|n| (n.clone(), format!("{to}.{}", n.rsplit('.').next().unwrap_or(&n)))).collect::<Vec<_>>();
        let edits = self.with(project, files, &new).map_err(fail)?;
        self.now(project, edits, &new);
        Ok(())
    }

    /// What is not on disk with new texts for `files`, and the lock file when declarations are called anew.
    fn with(&self, project: &Project, files: Files, new: &[(String, String)]) -> Result<Overlay, String> {
        let mut edits = self.edits.clone();
        edits.extend(files);
        let mut moves = Moves::new(project.lock(&self.edits)?.moves);
        for (_, name) in self.tree.decls() {
            if let Some(to) = renamed(&name, new) {
                moves.moved(&name, &to);
            }
        }
        if new.iter().any(|(from, to)| from != to) {
            edits.insert(PathBuf::from(Lock::FILE), Some(lock_of(&moves).to_string()));
        }
        Ok(edits)
    }

    fn now(&mut self, project: &Project, edits: Overlay, new: &[(String, String)]) {
        self.edits = edits;
        self.tree = Tree::of(&project.texts(&self.edits));
        let follow = std::mem::take(&mut self.follow);
        self.follow = follow.into_iter().map(|n| renamed(&n, new).unwrap_or(n)).collect();
        for n in &mut self.names {
            if let Some(to) = renamed(n, new) {
                *n = to;
            }
        }
    }

    fn whole(&self, target: &str) -> String {
        match self.tree.find(target) {
            Ok(Found::Decl(at)) => self.tree.name(&at),
            Ok(Found::Module(m)) => self.tree.files[m].module.clone(),
            Err(_) => target.to_string(),
        }
    }
}

/// What `name` is called when declarations have new names: itself, or one it is written inside.
fn renamed(name: &str, new: &[(String, String)]) -> Option<String> {
    new.iter().find_map(|(from, to)| {
        let rest = name.strip_prefix(from.as_str())?;
        (rest.is_empty() || rest.starts_with('.')).then(|| format!("{to}{rest}"))
    })
}

fn refused(request: &Request, why: Diag) -> Refused {
    Refused::new(vec![why], texts(request))
}

/// What `at` calls in the declaration `name`: the declaration itself, or something it binds.
fn meant(loaded: &Loaded, name: &str, at: Option<&str>) -> Result<Named, String> {
    let d = loaded.index().by_name(name).ok_or("the program does not have it")?.r;
    at.map_or(Ok(Named::Name(NameTarget::Decl(d))), |at| bound(&loaded.program, d, at))
}
