//! `edit`: a change of a program by the names of what it changes.
//!
//! A [`Request`] is several edits that hold together. [`propose`] makes them on the texts of a project and gives the
//! texts it would have, laid out, or says why not; it writes nothing. Whether the program still means something is
//! for [`crate::Project::check`] and its checks to say ([`outcome`]).
//!
//! 1. Every name and place is looked up in the texts as they are ([`tree`], [`part`]).
//! 2. Declarations get their new names and modules, and every word that means one follows ([`rename`], [`relocate`]).
//! 3. The texts of the request are put where they belong ([`step`]), from the end of each file to its start, so that
//!    no edit moves the place of another.

mod fresh;
mod named;
mod outcome;
pub(crate) mod part;
mod refused;
mod relocate;
pub(crate) mod rename;
mod request;
mod step;
mod taken;
mod text;
pub(crate) mod tree;
mod words;

use crate::project::file_of;
use crate::{Overlay, Project};
use part::{Kind, Parts, note_of};
use refused::{error, syntax, texts};
use spec_lang_diag::{Diag, Severity};
use spec_lang_ledger::Lock;
use spec_lang_syntax::ast::Tail;
use spec_lang_syntax::{FileId, SourceMap, Span, ast, format};
use spec_lang_wire::shown;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use step::{Act, Spot, Step};
use text::Text;
use tree::{At, File, Found, Tree};

pub(crate) use named::give;
pub(crate) use outcome::accepted;
pub use outcome::{Accepted, Came, Changed, Changes, Edited, Made, Others, Rerun, accept, edit};
pub(crate) use refused::written;
pub use refused::{Current, Refused};
pub use request::{Change, Edit, OPS, Place, Request, Rewrite};
pub use taken::Taken;

/// The texts a request gives a project.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Proposal {
    /// All that is not on disk, what was there before the request included.
    pub edits: Overlay,
    /// The declarations the request names or makes, by the names they have after it.
    pub targets: BTreeSet<String>,
    /// Those of them whose words it changes, and not only what they are called or where they stand.
    pub reworded: BTreeSet<String>,
    /// Those that call a variant, a parameter or a field by the new name it gives.
    pub follow: BTreeSet<String>,
}

/// What `request` makes of `project` with `unwritten`.
pub fn propose(project: &Project, unwritten: &Overlay, request: &Request) -> Result<Proposal, Refused> {
    let tree = Tree::of(&project.texts(unwritten));
    fresh::fresh(project, unwritten, &tree, request)?;
    let refused = |errors: Vec<Diag>| Refused::new(errors, texts(request));
    if !request.rewrites.is_empty() {
        return rewritten(project, unwritten, &tree, request);
    }
    if let Some(why) = nothing_with(request) {
        return Err(why);
    }
    if request.edits.iter().any(|e| matches!(e.change, Change::Renamed { .. })) {
        return named::noted(project, unwritten, &tree, request).map_err(|why| refused(vec![*why]));
    }
    let called = named::called(project, unwritten, tree, request)?;
    let mut maker = Maker { tree: called.tree, request, targets: BTreeSet::new(), reworded: BTreeSet::new() };
    let (mut steps, mut files) = (Vec::new(), BTreeMap::new());
    for (i, (e, name)) in request.edits.iter().zip(called.names).enumerate() {
        maker.plan(i, &Edit { target: name, ..e.clone() }, &mut steps, &mut files).map_err(refused)?;
    }
    maker.together(&steps).map_err(|why| refused(vec![why]))?;
    let (mut edits, lock) = (called.edits, Path::new(Lock::FILE));
    edits.extend(maker.made(steps, files).map_err(|why| refused(vec![why]))?);
    for (path, text) in edits.iter_mut().filter(|(path, text)| unwritten.get(*path) != Some(*text)) {
        // A text that does not parse stays as it is: loading it says what is wrong.
        if let Some(text) = text.as_mut().filter(|_| path.as_path() != lock)
            && let Ok(laid_out) = format(FileId(0), text)
        {
            *text = laid_out;
        }
    }
    if let Some(kept) = without_removed(project, &maker.tree, &edits) {
        edits.insert(lock.to_path_buf(), Some(kept.to_string()));
    }
    edits.retain(|path, text| path == lock || project.on_disk(path) != text.as_ref());
    Ok(Proposal { edits, targets: maker.targets, reworded: maker.reworded, follow: called.follow })
}

/// The files that `request` rewrites, laid out. Every declaration is one that it may change.
fn rewritten(project: &Project, unwritten: &Overlay, tree: &Tree, request: &Request) -> Result<Proposal, Refused> {
    let mut edits = unwritten.clone();
    for (path, Rewrite { from, to }) in &request.rewrites {
        if project.as_it_is(unwritten, path) != *from {
            let why = format!("{} is not what it was when this was offered: ask again", shown(path));
            return Err(Refused::new(vec![Diag::new(Severity::Error, "E-STALE", why)], SourceMap::new()));
        }
        // A text that does not parse stays as it is.
        let laid_out = to.as_ref().filter(|_| path != Path::new(Lock::FILE)).and_then(|to| format(FileId(0), to).ok());
        edits.insert(path.clone(), laid_out.or_else(|| to.clone()));
    }
    edits.retain(|path, text| path == Path::new(Lock::FILE) || project.on_disk(path) != text.as_ref());
    let names = |tree: &Tree| tree.decls().into_iter().map(|(_, name)| name).collect::<BTreeSet<_>>();
    let targets: BTreeSet<String> = names(tree).into_iter().chain(names(&Tree::of(&project.texts(&edits)))).collect();
    Ok(Proposal { edits, reworded: targets.clone(), targets, follow: BTreeSet::new() })
}

/// A text of nothing in the place of something is most likely meant to take it out.
fn nothing_with(request: &Request) -> Option<Refused> {
    let is_empty = |e: &&Edit| e.change.with().is_some_and(|with| with.trim().is_empty());
    let e = request.edits.iter().find(is_empty)?;
    let taken_out = |e: &Edit| match &e.change {
        // A declaration keeps its body.
        Change::Replace { at, with } if with.trim().is_empty() && at.as_deref() != Some("body") => {
            Edit { change: Change::Remove { at: at.clone() }, ..e.clone() }
        }
        _ => e.clone(),
    };
    let edits: Vec<Edit> = request.edits.iter().map(taken_out).collect();
    let what = match &e.change {
        Change::Replace { at: Some(at), .. } => format!("`{at}`"),
        _ => format!("`{}`", e.target),
    };
    let why = if edits == request.edits {
        "`with` has no text".to_string()
    } else {
        format!("`with` has no text: `remove` takes {what} out")
    };
    let instead = Request { edits, ..request.clone() };
    let instead = (!instead.edits.iter().any(|e| is_empty(&e))).then_some(instead);
    Some(Refused { instead, ..Refused::new(vec![error(&e.target, why)], texts(request)) })
}

/// The lock file without the names of declarations that were in `old` and are in no text now: another one that gets
/// such a name is another declaration.
fn without_removed(project: &Project, old: &Tree, edits: &Overlay) -> Option<Lock> {
    let names = |t: &Tree| t.decls().into_iter().map(|(_, name)| name).collect::<BTreeSet<_>>();
    let mut lock = project.lock(edits).ok().filter(|l| !l.moves.is_empty())?;
    let (old, new, count) = (names(old), names(&Tree::of(&project.texts(edits))), lock.moves.len());
    lock.moves.retain(|name, _| new.contains(name) || !old.contains(name));
    (lock.moves.len() < count).then_some(lock)
}

/// Whole files a request makes, rewrites or removes, by their paths.
type Files = BTreeMap<PathBuf, Option<String>>;

struct Maker<'r> {
    tree: Tree,
    request: &'r Request,
    targets: BTreeSet<String>,
    reworded: BTreeSet<String>,
}

/// Where the parts of an edit go: a declaration, and the file it is in.
struct Target<'t> {
    at: At,
    file: &'t File,
    decl: &'t ast::Decl,
    parts: Parts,
}

impl Maker<'_> {
    /// The steps one edit takes.
    fn plan(&mut self, i: usize, e: &Edit, steps: &mut Vec<Step>, files: &mut Files) -> Result<(), Vec<Diag>> {
        let file = FileId(u32::try_from(i).unwrap_or(u32::MAX));
        if let Change::Create { with } = &e.change {
            return self.create(e, file, with, files);
        }
        let found = self.tree.find(&e.target).map_err(|others| vec![self.tree.unknown(&e.target, &others)])?;
        let mut add = |file: usize, spot: Spot, act: Act| steps.push(Step { edit: i, file, spot, act });
        match found {
            Found::Module(m) => {
                let f = &self.tree.files[m];
                self.in_module(e, m, f, file, files, &mut add)?;
            }
            Found::Decl(at) => {
                let f = &self.tree.files[at.file];
                let Some(decl) = f.decl(&at.path) else { return Err(vec![self.tree.unknown(&e.target, &[])]) };
                let target = Target { parts: Parts::of(f, decl), file: f, decl, at };
                let name = self.tree.name(&target.at);
                self.in_decl(e, &name, &target, file, &mut add)?;
                match e.change {
                    Change::Remove { at: None } => {}
                    Change::Move { .. } | Change::Shift { at: None, .. } | Change::Rename { .. } => {
                        self.targets.insert(name);
                    }
                    _ => {
                        self.reworded.insert(name.clone());
                        self.targets.insert(name);
                    }
                }
            }
        }
        Ok(())
    }

    fn create(&mut self, e: &Edit, file: FileId, with: &str, files: &mut Files) -> Result<(), Vec<Diag>> {
        let fail = |why: String| vec![error(&e.target, why)];
        if e.target.split('.').any(|part| !is_name(part)) {
            return Err(fail(format!("`{}` is no name of a module: names with dots between them", e.target)));
        }
        let path = file_of(&e.target);
        if self.tree.files.iter().any(|f| f.path == path) || files.contains_key(&path) {
            return Err(fail(format!("there is a module `{}`: `add` puts something in it", e.target)));
        }
        match text::read(file, with) {
            Ok(Text::Decls(tree)) => {
                self.targets.extend(tree.decls.iter().map(|d| format!("{}.{}", e.target, d.name.name)));
                files.insert(path, Some(with.to_string()));
                Ok(())
            }
            Ok(_) => Err(fail("a module is made of `use` items and declarations".into())),
            Err(errors) => Err(syntax(&e.target, None, &errors)),
        }
    }

    /// An edit whose target is module `m`, the file `f`.
    fn in_module(
        &self,
        e: &Edit,
        m: usize,
        f: &File,
        file: FileId,
        files: &mut Files,
        add: &mut impl FnMut(usize, Spot, Act),
    ) -> Result<(), Vec<Diag>> {
        let fail = |why: String| vec![error(&f.module, why)];
        let decls = |with: &str| match text::read(file, with) {
            Ok(Text::Decls(tree)) => Ok(tree),
            Ok(_) => {
                Err(fail("a module holds `use` items and declarations: name the declaration this goes into".into()))
            }
            Err(errors) => Err(syntax(&f.module, None, &errors)),
        };
        match &e.change {
            Change::Replace { at: None, with } => {
                decls(with)?;
                if files.insert(f.path.clone(), Some(with.clone())).is_some() {
                    return Err(fail("two edits take the whole module".into()));
                }
            }
            Change::Remove { at: None } => {
                if files.insert(f.path.clone(), None).is_some() {
                    return Err(fail("two edits take the whole module".into()));
                }
            }
            Change::Add { place, with } => {
                let tree = decls(with)?;
                for u in new_uses(f, &tree) {
                    add(m, Spot::Uses, Act::Join(slice(with, u)));
                }
                let new = without_uses(with, &tree);
                match place {
                    _ if tree.decls.is_empty() => {}
                    None => add(m, Spot::Decls(Vec::new()), Act::Join(new)),
                    Some(Place::Before(other)) => add(m, self.beside(f, m, other)?, Act::Before(new)),
                    Some(Place::After(other)) => add(m, self.beside(f, m, other)?, Act::After(new)),
                    Some(Place::End(row)) => {
                        return Err(fail(format!(
                            "a module has no `{row}`: without `at` a declaration goes to its end"
                        )));
                    }
                }
            }
            Change::Remove { at: Some(at) } => {
                let path = at.trim().trim_start_matches("use ").trim_end_matches(';').trim();
                let found = f.ast.uses.iter().position(|u| u.path.dotted() == path);
                let i = found.ok_or_else(|| {
                    fail(format!("`{at}` is no `use` of {}; to remove a declaration, name it as the target", f.module))
                })?;
                add(m, Spot::Use(i), Act::Remove);
            }
            Change::Replace { at: Some(_), .. }
            | Change::Move { .. }
            | Change::Shift { .. }
            | Change::Rename { .. }
            | Change::Renamed { .. } => {
                return Err(fail(format!("`{}` is a module: this edit is of a declaration", f.module)));
            }
            Change::Create { .. } => {}
        }
        Ok(())
    }

    /// The declaration `other` of module `m`, to stand beside.
    fn beside(&self, f: &File, m: usize, other: &str) -> Result<Spot, Vec<Diag>> {
        let whole = format!("{}.{other}", f.module);
        let found = self.tree.find(&whole).or_else(|_| self.tree.find(other));
        match found {
            Ok(Found::Decl(at)) if at.file == m => Ok(Spot::Decl(at.path)),
            _ => Err(vec![error(&f.module, format!("`{other}` is no declaration of {}", f.module))]),
        }
    }

    /// An edit whose target is a declaration.
    fn in_decl(
        &self,
        e: &Edit,
        name: &str,
        t: &Target<'_>,
        file: FileId,
        add: &mut impl FnMut(usize, Spot, Act),
    ) -> Result<(), Vec<Diag>> {
        let fail = |why: String| vec![error(name, why)];
        let part = |i: usize| Spot::Part(t.at.path.clone(), i);
        let own = || Spot::Decl(t.at.path.clone());
        let m = t.at.file;
        match &e.change {
            Change::Replace { at: None, with } => match text::read(file, with).map_err(|e| syntax(name, None, &e))? {
                Text::Decls(tree) => {
                    let named = tree.decls.iter().filter(|d| d.name.name == t.decl.name.name).count();
                    if named != 1 {
                        let has: Vec<_> = tree.decls.iter().map(|d| format!("`{}`", d.name.name)).collect();
                        return Err(fail(format!(
                            "the text declares {}, not `{}`: `rename` gives it another name, `remove` and `add` make another declaration",
                            if has.is_empty() { "nothing".into() } else { has.join(", ") },
                            t.decl.name.name,
                        )));
                    }
                    for u in new_uses(t.file, &tree) {
                        add(m, Spot::Uses, Act::Join(slice(with, u)));
                    }
                    add(m, own(), Act::Replace(without_uses(with, &tree)));
                }
                Text::Notes(notes) => {
                    for (note, new) in notes.iter().zip(each(with, notes.iter().map(|n| n.span))) {
                        let same = |p: &part::Part| {
                            p.kind == Kind::Note && note_name(&p.name) == format!("@{}", note.path.dotted())
                        };
                        let there: Vec<usize> = positions(&t.parts, same);
                        match there.as_slice() {
                            [] => self.join_note(t, &note.path.dotted(), new, add),
                            [one] => add(m, part(*one), Act::Replace(new)),
                            _ => {
                                let n = note.path.dotted();
                                return Err(fail(format!("it has several `@{n}`: say which with `at`, as `@{n}[0]`")));
                            }
                        }
                    }
                }
                Text::Stmts => {
                    return Err(fail("a statement by itself replaces nothing: say what with `at`, or `add` it".into()));
                }
            },
            Change::Replace { at: Some(at), with } => {
                let i = self.part(name, t, at)?;
                let new = text::part(t.parts.parts[i].kind, file, with).map_err(|e| syntax(name, Some(at), &e))?;
                add(m, part(i), Act::Replace(new));
            }
            Change::Add { place: None, with } => match text::read(file, with).map_err(|e| syntax(name, None, &e))? {
                Text::Decls(tree) if matches!(t.decl.tail, Tail::Children(_)) => {
                    add(m, Spot::Decls(t.at.path.clone()), Act::Join(without_uses(with, &tree)));
                }
                Text::Decls(_) => {
                    let short = &t.decl.name.name;
                    return Err(fail(format!(
                        "a declaration goes into a module: `target` {}, `after` {short}",
                        t.file.module
                    )));
                }
                Text::Notes(notes) => {
                    for (note, new) in notes.iter().zip(each(with, notes.iter().map(|n| n.span))) {
                        self.join_note(t, &note.path.dotted(), new, add);
                    }
                }
                Text::Stmts => {
                    let new = with.trim().to_string();
                    match positions(&t.parts, |p| p.name == "body.stmt[0]").as_slice() {
                        [first] => add(m, part(*first), Act::Before(new)),
                        _ if self.row(t, "body").is_some_and(|r| r.kind == Kind::Stmt) => {
                            add(m, Spot::Row(t.at.path.clone(), "body".into()), Act::Join(new));
                        }
                        _ => {
                            return Err(fail(
                                "its body is no block, so no statement goes into it: replace `body`".into(),
                            ));
                        }
                    }
                }
            },
            Change::Add { place: Some(Place::End(row)), with } => {
                let new = |kind: Kind| text::part(kind, file, with).map_err(|e| syntax(name, Some(row), &e));
                match (self.row(t, row), note_of(row)) {
                    (Some(r), _) => add(m, Spot::Row(t.at.path.clone(), row.clone()), Act::Join(new(r.kind)?)),
                    (None, Some(note)) => self.join_note(t, note, format!("@{note}({}\n)", new(Kind::Arg)?), add),
                    (None, None) => {
                        let rows: Vec<_> = t.parts.rows.iter().map(|r| format!("`{}`", r.name)).collect();
                        return Err(fail(format!(
                            "it has no row `{row}` to add to{}",
                            if rows.is_empty() { String::new() } else { format!("; it has {}", rows.join(", ")) }
                        )));
                    }
                }
            }
            Change::Add { place: Some(place @ (Place::Before(at) | Place::After(at))), with } => {
                let i = self.part(name, t, at)?;
                let kind = t.parts.parts[i].kind;
                if kind == Kind::Body {
                    return Err(fail("a declaration has one body: `body.stmt[0]` is a place beside others".into()));
                }
                let new = text::part(kind, file, with).map_err(|e| syntax(name, Some(at), &e))?;
                add(m, part(i), if matches!(place, Place::Before(_)) { Act::Before(new) } else { Act::After(new) });
            }
            Change::Remove { at: None } => add(m, own(), Act::Remove),
            Change::Remove { at: Some(at) } => {
                let i = self.part(name, t, at)?;
                if t.parts.parts[i].kind == Kind::Body {
                    return Err(fail("a declaration keeps its body: replace it, or remove the declaration".into()));
                }
                add(m, part(i), Act::Remove);
            }
            Change::Shift { at: None, place } => {
                let (Place::Before(other) | Place::After(other) | Place::End(other)) = place;
                let spot = self.beside(t.file, m, other)?;
                if spot == own() {
                    return Err(fail("it stands beside itself already".into()));
                }
                // In the braces of a type it would have another name, and nobody asked for that.
                if let Spot::Decl(there) = &spot
                    && there.split_last().map(|x| x.1) != t.at.path.split_last().map(|x| x.1)
                {
                    let why = format!("it does not stand among the declarations that `{other}` stands among");
                    return Err(fail(format!("{why}: there it would have another name")));
                }
                let text = with_comments(t.file, t.decl.span);
                add(m, own(), Act::Remove);
                add(m, spot, if matches!(place, Place::Before(_)) { Act::Before(text) } else { Act::After(text) });
            }
            Change::Shift { at: Some(at), place } => {
                let (Place::Before(other) | Place::After(other) | Place::End(other)) = place;
                let (i, j) = (self.part(name, t, at)?, self.part(name, t, other)?);
                let (from, to) = (&t.parts.parts[i], &t.parts.parts[j]);
                if i == j || from.kind != to.kind || from.kind == Kind::Body {
                    return Err(fail(format!("`{}` does not go beside `{}`", from.name, to.name)));
                }
                let text = with_comments(t.file, from.span);
                // The last value of a note takes the note with it, and what is said about that.
                let text = match t.parts.alone_in(i) {
                    Some(note) => commented(t.file, note, text),
                    None => text,
                };
                add(m, part(i), Act::Remove);
                add(m, part(j), if matches!(place, Place::Before(_)) { Act::Before(text) } else { Act::After(text) });
            }
            Change::Move { .. } | Change::Rename { .. } | Change::Renamed { .. } | Change::Create { .. } => {}
        }
        Ok(())
    }

    fn row<'t>(&self, t: &'t Target<'_>, name: &str) -> Option<&'t part::Row> {
        t.parts.rows.iter().find(|r| r.name == name)
    }

    /// A new note, in the order a reader looks for them: the reason first, the tests of the declaration last. A
    /// guard goes after the others, so that whatever they refuse they still refuse the same way.
    fn join_note(&self, t: &Target<'_>, name: &str, new: String, add: &mut impl FnMut(usize, Spot, Act)) {
        let rank = |name: &str| match name {
            "why" => 0,
            "cases" | "given" => 2,
            _ => 1,
        };
        let notes = t.decl.notes.iter().enumerate();
        let before = notes.filter(|(_, n)| rank(&n.path.dotted()) <= rank(name)).map(|(i, _)| i).max();
        let at = |i: usize| positions(&t.parts, |p| p.kind == Kind::Note).get(i).copied();
        let part = |i: usize| Spot::Part(t.at.path.clone(), i);
        match (before.and_then(at), at(0)) {
            (Some(i), _) => add(t.at.file, part(i), Act::After(new)),
            (None, Some(first)) => add(t.at.file, part(first), Act::Before(new)),
            (None, None) => {
                // No note yet: the declaration starts with its head.
                let whole = format!("{new}\n{}", t.file.slice(t.decl.span));
                add(t.at.file, Spot::Decl(t.at.path.clone()), Act::Replace(whole));
            }
        }
    }

    /// The part of `t` that `at` names: by its name, or by its own text when no other has it.
    fn part(&self, name: &str, t: &Target<'_>, at: &str) -> Result<usize, Vec<Diag>> {
        let named = positions(&t.parts, |p| p.name == at);
        let found = if named.is_empty() {
            let wanted = tree::lexemes(at);
            positions(&t.parts, |p| !wanted.is_empty() && tree::lexemes(t.file.slice(p.span)) == wanted)
        } else {
            named
        };
        let show = |i: &usize| {
            let p = &t.parts.parts[*i];
            format!("{} `{}`", p.name, brief(t.file.slice(p.span)))
        };
        match found.as_slice() {
            [one] => Ok(*one),
            [] => {
                let d = error(name, format!("no part `{at}` in it")).with_at(at);
                let all: Vec<String> = (0..t.parts.parts.len()).map(|i| show(&i)).collect();
                Err(vec![all.into_iter().fold(d, Diag::with_note)])
            }
            many => {
                let d = error(name, format!("`{at}` stands in it {} times: say which", many.len())).with_at(at);
                Err(vec![many.iter().map(show).fold(d, Diag::with_note)])
            }
        }
    }

    /// No two steps want the same text.
    fn together(&self, steps: &[Step]) -> Result<(), Diag> {
        for (i, a) in steps.iter().enumerate() {
            for b in steps.iter().skip(i + 1).filter(|b| b.file == a.file) {
                if a.clashes(b, &self.tree.files[a.file]) {
                    let target = &self.request.edits[b.edit].target;
                    return Err(error(target, format!("edits[{}] and edits[{}] change the same text", a.edit, b.edit)));
                }
            }
        }
        Ok(())
    }

    /// The new text of every file that has one.
    fn made(&self, mut steps: Vec<Step>, mut files: Files) -> Result<Files, Diag> {
        steps.sort_by_cached_key(|s| (s.file, s.turn(&self.tree.files[s.file])));
        let mut now: BTreeMap<usize, File> = BTreeMap::new();
        for s in &steps {
            let old = &self.tree.files[s.file];
            let target = &self.request.edits[s.edit].target;
            if files.contains_key(&old.path) {
                return Err(error(target, "another edit takes the whole module"));
            }
            let text = s.made(now.get(&s.file).unwrap_or(old));
            let text =
                text.ok_or_else(|| error(target, format!("edits[{}] has no place behind the others", s.edit)))?;
            now.insert(s.file, File::read(s.file, &old.path, text));
        }
        for f in now.into_values() {
            let empty = f.errors.is_empty() && f.ast.decls.is_empty() && f.ast.comments.is_empty();
            files.insert(f.path, (!empty).then_some(f.text));
        }
        Ok(files)
    }
}

fn positions(parts: &Parts, is: impl Fn(&part::Part) -> bool) -> Vec<usize> {
    parts.parts.iter().enumerate().filter(|(_, p)| is(p)).map(|(i, _)| i).collect()
}

/// `@guard` for `@guard[1]`.
fn note_name(part: &str) -> &str {
    part.split_once('[').map_or(part, |(name, _)| name)
}

fn slice(text: &str, span: Span) -> String {
    text.get(span.lo as usize..span.hi as usize).unwrap_or("").to_string()
}

/// The texts of things that stand one after the other, each with the comments before it.
fn each(text: &str, spans: impl Iterator<Item = Span>) -> Vec<String> {
    let mut from = 0;
    let one = |s: Span| {
        let part = text.get(from..s.hi as usize).unwrap_or("").trim().to_string();
        from = s.hi as usize;
        part
    };
    spans.map(one).collect()
}

/// The `use` items of `new` that `f` does not have.
fn new_uses(f: &File, new: &ast::File) -> Vec<Span> {
    let has = |u: &ast::Use| f.ast.uses.iter().any(|x| x.path.dotted() == u.path.dotted());
    new.uses.iter().filter(|u| !has(u)).map(|u| u.span).collect()
}

/// A text without the `use` items it starts with.
fn without_uses(text: &str, tree: &ast::File) -> String {
    let from = tree.uses.last().map_or(0, |u| u.span.hi as usize);
    text.get(from..).unwrap_or("").trim().to_string()
}

/// A thing with the comments that are about it: those right above it, and the one behind it or its comma.
fn with_comments(f: &File, span: Span) -> String {
    commented(f, span, f.slice(span).to_string())
}

/// `inner` with the comments that are about what stands at `span`.
fn commented(f: &File, span: Span, inner: String) -> String {
    let end = f.comma(span.hi).map_or(span.hi, |comma| comma.hi);
    let above = f.text.get(step::lead(f, span)..span.lo as usize).unwrap_or("");
    let behind = f.text.get(end as usize..step::tail(f, end)).unwrap_or("").trim();
    let gap = if step::ends_in_comment(&inner) { "\n" } else { " " };
    if behind.is_empty() { format!("{above}{inner}") } else { format!("{above}{inner}{gap}{behind}") }
}

/// The first words of a text, on one line.
fn brief(text: &str) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() > 60 { line.chars().take(59).chain(['…']).collect() } else { line }
}

/// Whether a text is one word that can name something.
fn is_name(text: &str) -> bool {
    let decl = format!("a {text};");
    let parsed = spec_lang_syntax::parse_file(FileId(0), &decl);
    parsed.is_ok_and(
        |f| matches!(f.decls.as_slice(), [d] if d.name.name == text && d.params.is_none() && d.result.is_none()),
    )
}

#[cfg(test)]
mod tests;
