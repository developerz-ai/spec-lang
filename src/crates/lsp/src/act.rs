//! What an editor offers to do at a place: the edits that mend what is wrong there, one or all of a kind, and what can be
//! worked out for a declaration and written beside it.

use crate::diagnose::{Fix, Found};
use crate::place;
use crate::state::State;
use crate::view::Here;
use crate::workspace::{Doc, Workspace};
use spec_lang_diag::Diag;
use spec_lang_ir::{DeclRef, NameTarget};
use spec_lang_verbs::Overlay;
use spec_lang_verbs::edges::Edges;
use spec_lang_verbs::edit::{Accepted, Change, Edit, Place, Proposal, Refused, Request, accept, propose};
use spec_lang_verbs::fill;
use spec_lang_verbs::names::{Named, at};
use spec_lang_wire::{Json, Object, shown};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// The command that writes the rows of `edges`: they are looked for when somebody asks, and that can take a while.
pub(crate) const PIN: &str = "spec-lang.pin";
/// The command that looks for bodies for a hole. What it finds is offered at the hole, until the text changes.
pub(crate) const FILL: &str = "spec-lang.fill";
/// The command that puts a declaration into another module, with every word that names it.
pub(crate) const TO_MODULE: &str = "spec-lang.move";
/// More modules than this are no choice: `spec-lang edit --move` takes any.
const MODULES: usize = 12;
/// What the editor does itself, where it says that it can: show how a check came to be red.
const SHOW_STORY: &str = "spec-lang.showStory";

const QUICK: &str = "quickfix";
const REWRITE: &str = "refactor.rewrite";
const MOVE: &str = "refactor.move";
const FIX_ALL: &str = "source.fixAll";

pub(crate) const KINDS: [&str; 4] = [QUICK, REWRITE, MOVE, FIX_ALL];

/// What somebody asks for: a range, and the kinds of action they want, all where they name none.
pub(crate) struct Asked<'a> {
    pub(crate) lo: u32,
    pub(crate) hi: u32,
    pub(crate) only: Vec<&'a str>,
    /// The editor can show a story.
    pub(crate) shows_stories: bool,
}

impl Asked<'_> {
    /// A kind is asked for by itself or by a word that it begins with, `refactor`.
    fn wants(&self, kind: &str) -> bool {
        let is = |of: &&str| kind.strip_prefix(*of).is_some_and(|rest| rest.is_empty() || rest.starts_with('.'));
        self.only.is_empty() || self.only.iter().any(is)
    }
}

/// `textDocument/codeAction`.
pub(crate) fn actions(w: &Workspace, doc: &Doc, asked: &Asked<'_>) -> Json {
    let Some(state) = w.state(doc) else { return Json::Arr(Vec::new()) };
    let own = crate::uri::path(&doc.uri);
    let here: Vec<&Found> = state.found.iter().filter(|f| f.path == own).collect();
    let named = named(w, doc, asked.lo);
    let checked = named.as_ref().map(|(at, d)| at.p.qualified(at.p.info(*d)));
    // What a check says stands in its body, and is asked for at its name too.
    let there = here.iter().filter(|f| {
        f.span.is_some_and(|s| s.lo <= asked.hi && asked.lo <= s.hi) || checked.is_some() && f.check_of == checked
    });
    let mut out = Vec::new();
    if asked.wants(QUICK) {
        out.extend(filling(w, state, doc, asked));
        let mut alike: Vec<&str> = Vec::new();
        for f in there {
            out.extend(f.fixes.iter().map(|fix| mending(w, f, fix)));
            if !alike.contains(&f.code) {
                alike.push(f.code);
                out.extend(all_of(w, &here, f.code));
            }
            out.extend(asked.shows_stories.then(|| story(state, doc, f)).flatten());
        }
    }
    if let Some((here, d)) = named {
        out.extend(asked.wants(REWRITE).then(|| pin(doc, &here, d)).flatten());
        out.extend(asked.wants(MOVE).then(|| moves(doc, &here, d)).into_iter().flatten());
    }
    // Whoever saves with it wants it, and nobody else has it among what is offered.
    if !asked.only.is_empty() && asked.wants(FIX_ALL) {
        let (changes, count) = together(w, &here, |_| true);
        if count > 0 {
            out.push(action(format!("Make the {count} edits that are the only answer"), FIX_ALL).set("edit", changes));
        }
    }
    out.into()
}

fn action(title: impl Into<String>, kind: &str) -> Object {
    Object::new().set("title", title.into()).set("kind", kind)
}

fn command(title: &str, command: &str, arguments: &[&str]) -> Object {
    Object::new()
        .set("title", title)
        .set("command", command)
        .set("arguments", Json::from_iter(arguments.iter().copied()))
}

/// The one edit of a diagnostic.
fn mending(w: &Workspace, f: &Found, fix: &Fix) -> Object {
    action(&fix.title, QUICK)
        .set("diagnostics", Json::from_iter([f.diagnostic.clone()]))
        .set("isPreferred", fix.sure)
        .set("edit", edit(w, fix.edits.clone()))
}

/// The same for every other diagnostic of this code in the document, where there is one.
fn all_of(w: &Workspace, here: &[&Found], code: &str) -> Option<Object> {
    let (changes, count) = together(w, here, |f| f.code == code);
    (count > 1).then(|| action(format!("Mend all {count} of {code} in this file"), QUICK).set("edit", changes))
}

/// The sure edits of these diagnostics as one, and of how many. Of two that change the same text the first is made: the
/// other is there afterwards, if it is still wrong.
fn together(w: &Workspace, all: &[&Found], wanted: impl Fn(&Found) -> bool) -> (Object, usize) {
    let mut edits: BTreeMap<PathBuf, Vec<Object>> = BTreeMap::new();
    let mut count = 0;
    for fix in all.iter().filter(|f| wanted(f)).filter_map(|f| f.fixes.iter().find(|fix| fix.sure)) {
        let is_free = |(path, new): (&PathBuf, &Vec<Object>)| {
            let known = edits.get(path).map_or(&[][..], Vec::as_slice);
            new.iter().all(|a| known.iter().all(|b| are_apart(a, b)))
        };
        if fix.edits.iter().all(is_free) {
            count += 1;
            fix.edits.iter().for_each(|(path, new)| edits.entry(path.clone()).or_default().extend(new.iter().cloned()));
        }
    }
    edits.values_mut().for_each(|all| all.sort_by_key(|e| bounds(e).0));
    (edit(w, edits), count)
}

type LineAndColumn = (Option<i128>, Option<i128>);

/// Where an edit of the protocol begins and ends.
fn bounds(edit: &Object) -> (LineAndColumn, LineAndColumn) {
    let place = |end: &str| {
        let number = |key: &str| edit.get("range")?.get(end)?.get(key)?.as_int();
        (number("line"), number("character"))
    };
    (place("start"), place("end"))
}

fn are_apart(a: &Object, b: &Object) -> bool {
    let ((from, to), (start, end)) = (bounds(a), bounds(b));
    // Two texts put at one place would come in an order that nobody chose.
    to <= start && from != start || end <= from && from != start
}

/// A `WorkspaceEdit`.
fn edit(w: &Workspace, edits: BTreeMap<PathBuf, Vec<Object>>) -> Object {
    let changes = edits.into_iter().filter_map(|(path, edits)| Some((w.text(&path)?.0, Json::from(edits))));
    Object::new().set("changes", changes.collect::<Object>())
}

/// The bodies that were found for the hole that stands here, and a row for each answer where they differ; before
/// somebody has looked, the command that does.
fn filling(w: &Workspace, state: &State, doc: &Doc, asked: &Asked<'_>) -> Vec<Object> {
    let hole = || {
        let here = w.here(&doc.uri, asked.lo)?;
        fill::at(&state.sound().ok()?.program, here.file, asked.lo, asked.hi)
    };
    let Some(name) = hole() else { return Vec::new() };
    let Some(found) = state.filled.get(&name) else {
        let title = format!("Look for bodies for `{name}`");
        return vec![action(&title, QUICK).set("command", command(&title, FILL, &[&doc.uri, &name]))];
    };
    let is_only = found.bodies.len() == 1;
    let bodies = found.bodies.iter().map(|b| (format!("Write `{}`: {}", b.body, b.passed()), &b.edit, is_only));
    let choices = found.questions.iter().flat_map(|q| &q.choices);
    let rows = choices.map(|c| (format!("Say what is meant: `{}`", c.row()), &c.check, false));
    // One that the texts leave no place for is not offered. That each checks was asked when it was found.
    let one = |(title, request, is_sure): (String, &Request, bool)| {
        let (project, unwritten) = state.read.as_ref()?;
        let edit = changes(w, project.dir(), unwritten, &propose(project, unwritten, request).ok()?.edits);
        Some(action(title.replace('\n', " "), QUICK).set("isPreferred", is_sure).set("edit", edit))
    };
    bodies.chain(rows).filter_map(one).collect()
}

/// How the check came to be red, where the editor can show it.
fn story(state: &State, doc: &Doc, f: &Found) -> Option<Object> {
    let decl = f.check_of.as_ref().filter(|_| f.check.as_ref().is_some_and(|c| state.stories.contains_key(c)))?;
    let title = "Show the run that breaks this";
    Some(action(title, QUICK).set("command", command(title, SHOW_STORY, &[&doc.uri, decl])))
}

/// The declaration whose own name stands here.
fn named<'w>(w: &'w Workspace, doc: &Doc, offset: u32) -> Option<(Here<'w>, DeclRef)> {
    let here = w.here(&doc.uri, offset)?;
    let (Named::Name(NameTarget::Decl(d)), span) = at(here.p, here.file, here.offset)? else { return None };
    (here.p.info(d).name_span == span).then_some((here, d))
}

/// The rows that pin the edges of a `fn` or a rule.
fn pin(doc: &Doc, here: &Here<'_>, d: DeclRef) -> Option<Object> {
    let title = match d {
        DeclRef::Fn(_) => "Write the `@cases` at its edges",
        DeclRef::Rule(_) => "Write a test of its edges",
        _ => return None,
    };
    let decl = here.p.qualified(here.p.info(d));
    Some(action(title, REWRITE).set("command", command(title, PIN, &[&doc.uri, &decl])))
}

/// The same declaration in each other module of the project.
fn moves(doc: &Doc, here: &Here<'_>, d: DeclRef) -> Vec<Object> {
    let (p, info) = (here.p, here.p.info(d));
    let is_of_the_project = |path: &str| here.project.path_of(path).is_some();
    let others = p.modules.iter().filter(|m| m.library.is_none() && m.id != info.module && is_of_the_project(&m.path));
    let names: Vec<&str> = others.map(|m| m.name.as_str()).collect();
    // What stands in a type goes with it.
    if names.len() > MODULES || info.owner.is_some() || p.is_part(d) {
        return Vec::new();
    }
    let decl = p.qualified(info);
    let one = |to: &str| {
        let title = format!("Move `{}` to `{to}`", info.name);
        action(&title, MOVE).set("command", command(&title, TO_MODULE, &[&doc.uri, &decl, to]))
    };
    names.into_iter().map(one).collect()
}

/// The edit that puts a declaration into another module, or why it cannot be there.
pub(crate) fn moved(w: &Workspace, uri: &str, decl: &str, to: &str) -> Result<Json, String> {
    let state = w.doc(uri).and_then(|doc| w.state(doc)).ok_or("this file is not open")?;
    let change = Change::Move { to: to.into() };
    write(w, state, vec![Edit { target: decl.into(), base: None, change }])
}

/// What `spec-lang edit` makes of the texts that the editor has, or why it does not. The program is checked for it: this is
/// for what somebody has picked, and not for what is only offered.
fn write(w: &Workspace, state: &State, edits: Vec<Edit>) -> Result<Json, String> {
    let (project, unwritten) = state.read.as_ref().ok_or("the project cannot be read")?;
    let request = Request { edits, ..Request::default() };
    let made = to_write(accept(project, unwritten, &request, w.store()))?;
    if let Some((path, _)) = made.edits.iter().find(|(_, text)| text.is_none()) {
        return Err(format!("nothing would be left in {}: move the file", shown(path)));
    }
    Ok(changes(w, project.dir(), unwritten, &made.edits).into())
}

/// An edit that an editor makes, or in the words of `spec-lang edit` why it would refuse it.
pub(crate) fn to_write(made: Result<Accepted, Refused>) -> Result<Proposal, String> {
    let said = |errors: &[Diag]| errors.iter().map(|d| d.message.as_str()).collect::<Vec<_>>().join("\n");
    let made = made.map_err(|refused| said(&refused.errors))?;
    match made.breaks() {
        Some(stopped) => Err(said(stopped.errors())),
        None => Ok(made.proposal),
    }
}

/// The edit that writes the rows of `found` beside their declaration, or why there are none to write.
pub(crate) fn pinned(w: &Workspace, state: &State, found: &Edges) -> Result<Json, String> {
    let nothing = || {
        let why = if found.choices.is_empty() {
            "it chooses nothing: every call goes one way"
        } else if found.drawn {
            "it draws numbers or ids, and a test draws others"
        } else if found.part_of.is_some() {
            "its text is that of a kind"
        } else {
            "its edges are pinned, or need what no row can say"
        };
        format!("no rows for `{}`: {why}", found.decl)
    };
    let module = found.decl.rsplit_once('.').map_or("", |(module, _)| module);
    let add = |target: &str, place: Option<Place>, with: &String| Edit {
        target: target.into(),
        base: None,
        change: Change::Add { place, with: with.clone() },
    };
    let p = state.program.as_ref().ok_or("the program is not known")?.program();
    let has_table = matches!(p.find_decl(&found.decl), Ok(DeclRef::Fn(f)) if !p.func(f).cases.is_empty());
    // A test ends with its body, a note with its bracket.
    let (tests, tables): (Vec<&String>, Vec<&String>) = found.table.iter().partition(|x| x.trim_end().ends_with('}'));
    let mut edits: Vec<Edit> = if has_table {
        // A declaration has one `@cases`.
        found.rows.iter().map(|row| add(&found.decl, Some(Place::End("case".into())), row)).collect()
    } else {
        tables.into_iter().map(|note| add(&found.decl, None, note)).collect()
    };
    edits.extend(tests.into_iter().map(|test| add(module, None, test)));
    if edits.is_empty() { Err(nothing()) } else { write(w, state, edits) }
}

/// What makes the texts of an editor those of `new`.
fn changes(w: &Workspace, dir: &std::path::Path, old: &Overlay, new: &Overlay) -> Object {
    let changed = new.iter().filter(|(path, text)| old.get(*path) != Some(*text));
    let edits = changed.filter_map(|(path, text)| {
        let path = dir.join(path);
        let (_, now) = w.text(&path)?;
        Some((path, vec![place::change(&now, text.as_deref()?)?]))
    });
    edit(w, edits.collect())
}
