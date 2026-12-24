//! Bodies for a hole: what the types, the cases and the laws of a program leave of all that somebody could write there,
//! the shortest first. No model is asked, and nothing is written unless somebody says which.
//!
//! | Module | Holds |
//! |---|---|
//! | `around` | what stands at a hole: its type and the names it may use |
//! | `apart` | the smallest input on which the bodies differ, as a question with a check for each answer |
//! | `tell` | all of it as text and JSON |
//!
//! `crates/fill` makes the bodies and asks the checks with a part of their samples. What is offered here was loaded as
//! an edit of the program, and every check that reads it has run whole.

mod apart;
mod around;
mod tell;

use crate::edit::{Change, Edit, Request, accept};
use crate::test::all as checks_of;
use crate::{Loaded, Overlay, Project};
use apart::Asker;
pub use apart::{Choice, Question};
pub use around::{Missing, Named};
use spec_lang_cache::{Runs, Store};
use spec_lang_fill::{Body, Budget, Ended, Found, Hole, Missed, Scratch, Stands, Taken, Takes, holes, search};
use spec_lang_ir::{DeclRef, Program};
use spec_lang_syntax::{FileId, Span};
use spec_lang_testing::{Check, Config, Evidence, Status, Stops};
use spec_lang_types::Checked;
use spec_lang_world::stack::with_stack;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
pub use tell::{listed, reply_of};

/// So many bodies are offered at most.
pub const MOST: usize = 5;

/// Evaluation steps a search may take, unless somebody says otherwise.
pub const STEPS: u64 = 5_000_000;

/// The operations that are wrong are left out, and what is left is asked again, so many times at most: some errors are
/// told only when there are no others.
const TRIES: usize = 16;

/// The whole checks of the bodies may take so many times the steps of the search together: then no other is looked at.
/// The one that runs is run to its end, as `test` would.
const WHOLE: u64 = 10;

/// How much is tried.
#[derive(Clone, Copy)]
pub struct Tries<'a> {
    /// The evaluation steps of the search. The checks of what it found run whole, beside them.
    pub steps: u64,
    pub config: Config,
    /// Nobody wants the answer any more.
    pub stops: Stops<'a>,
}

impl Default for Tries<'_> {
    fn default() -> Self {
        Tries { steps: STEPS, config: Config::default(), stops: &|| false }
    }
}

impl std::fmt::Debug for Tries<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Tries").field("steps", &self.steps).field("config", &self.config).finish_non_exhaustive()
    }
}

/// What was found for one hole.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Filled {
    pub hole: Missing,
    /// The shortest first.
    pub bodies: Vec<Candidate>,
    /// Where they differ.
    pub questions: Vec<Question>,
    /// Bodies that pass and answer like a shorter one as far as was looked.
    pub alike: usize,
    pub looked: Looked,
    /// The body that came nearest, where none passes.
    pub nearest: Option<Missed>,
}

/// How far a search went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Looked {
    /// Every body made of so many names, numbers and operations was looked at.
    pub whole: u16,
    /// Of those that give something else than every shorter one, how many.
    pub terms: usize,
    pub steps: u64,
    pub most: u64,
    pub ended: Ended,
}

/// A body that passes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub body: String,
    /// What puts it there, for `edit`.
    pub edit: Request,
    /// The checks that read it and pass, each with how hard it tried.
    pub checks: Vec<(String, Evidence)>,
    /// A number, a text or a name in it stands nowhere but in an example.
    pub special: bool,
}

/// The holes of the project's own declarations.
pub fn missing(loaded: &Loaded<Checked>) -> Vec<Missing> {
    let all = own_holes(&loaded.program);
    all.iter().map(|h| Missing::of(loaded, h, name_of(&loaded.program.prog, &all, h))).collect()
}

fn own_holes(program: &Checked) -> Vec<Hole> {
    let p = &program.prog;
    let is_own = |h: &Hole| p.module(p.info(h.decl).module).library.is_none();
    holes(program).into_iter().filter(is_own).collect()
}

/// The hole of a sound program that stands between two places of a file, by a name that [`fill`] takes.
pub fn at(program: &Checked, file: FileId, lo: u32, hi: u32) -> Option<String> {
    let all = own_holes(program);
    let hole = all.iter().find(|h| h.at.file == file && h.at.lo <= hi && lo <= h.at.hi)?;
    Some(name_of(&program.prog, &all, hole))
}

/// The holes that `name` means: `price` or `?price`, the declaration it is in, `shop.price` or `price`, or both,
/// `shop.price?price`. A name alone is a hole before it is a declaration.
fn called<'h>(p: &Program, all: &'h [Hole], name: &str) -> Vec<&'h Hole> {
    let is_in = |h: &&Hole, decl: &str| {
        let whole = p.qualified(p.info(h.decl));
        whole == decl || whole.strip_suffix(decl).is_some_and(|rest| rest.ends_with('.'))
    };
    match name.trim_start_matches('?').split_once('?') {
        Some((decl, name)) => all.iter().filter(|h| h.name == name && is_in(h, decl)).collect(),
        None => {
            let name = name.trim_start_matches('?');
            let by_name: Vec<&Hole> = all.iter().filter(|h| h.name == name).collect();
            if by_name.is_empty() { all.iter().filter(|h| is_in(h, name)).collect() } else { by_name }
        }
    }
}

/// The shortest name that means this hole alone.
fn name_of(p: &Program, all: &[Hole], hole: &Hole) -> String {
    let decl = p.qualified(p.info(hole.decl));
    let whole = format!("{decl}?{}", hole.name);
    let means_it = |name: &String| matches!(called(p, all, name).as_slice(), [one] if one.at == hole.at);
    [hole.name.clone(), decl].into_iter().find(means_it).unwrap_or(whole)
}

/// The one hole that `name` means; without a name, the only one.
fn meant(p: &Program, all: &[Hole], name: Option<&str>) -> Result<Hole, String> {
    let listed = |of: &[&Hole]| {
        of.iter().map(|h| format!("?{} in {}", h.name, p.qualified(p.info(h.decl)))).collect::<Vec<_>>().join(", ")
    };
    let every: Vec<&Hole> = all.iter().collect();
    let found = name.map_or_else(|| every.clone(), |name| called(p, all, name));
    match (found.as_slice(), name) {
        ([one], _) => Ok((*one).clone()),
        (_, _) if all.is_empty() => {
            Err("the program has no hole: write `?name` where a body or a value is missing".into())
        }
        ([], Some(name)) => Err(format!("`{name}` is no hole here; there are: {}", listed(&every))),
        (many, _) => Err(format!("name one hole: {}", listed(many))),
    }
}

/// Look for bodies for the hole that `name` means.
pub fn fill(
    project: &Project,
    unwritten: &Overlay,
    loaded: &Loaded<Checked>,
    name: Option<&str>,
    tries: Tries<'_>,
    store: &Store,
) -> Result<Filled, String> {
    with_stack(|| filled(project, unwritten, loaded, name, tries, store))
}

fn filled(
    project: &Project,
    unwritten: &Overlay,
    loaded: &Loaded<Checked>,
    name: Option<&str>,
    tries: Tries<'_>,
    store: &Store,
) -> Result<Filled, String> {
    let (program, p) = (&loaded.program, &loaded.program.prog);
    let all = own_holes(program);
    let hole = meant(p, &all, name)?;
    // With more jobs what the checks took is counted otherwise, and that says when it is enough.
    let judge = Judge { project, unwritten, p, hole: &hole, config: Config { jobs: 1, ..tries.config }, store };
    let asker = Asker { project, p, asked: asked(loaded, hole.decl), config: tries.config, store };
    let (mut taken, mut killers): (Vec<(u16, Standing)>, Vec<String>) = (Vec::new(), Vec::new());
    let whole = AtomicU64::new(0);
    let mut takes = |body: &Body| {
        let Some(there) = judge.there(body) else { return Taken::Wrong };
        // What answers like another passes what that passes, as far as was looked, and is no choice.
        if taken.iter().any(|(_, known)| asker.are_alike(&known.there, &there.program)) {
            return Taken::Alike;
        }
        let (held, steps) = judge.held(body, there, &mut killers);
        whole.fetch_add(steps, Relaxed);
        match held {
            Ok(held) => {
                taken.push((body.weight, held));
                Taken::New
            }
            Err(check) => Taken::Refused(check),
        }
    };
    let most = tries.steps.saturating_mul(WHOLE);
    let stops = || (tries.stops)() || whole.load(Relaxed) >= most;
    let found = look(project, unwritten, program, &hole, Tries { stops: &stops, ..tries }, &mut takes)?;
    // One that was put together may have come before a lighter one.
    taken.sort_by_key(|(weight, _)| *weight);
    let taken: Vec<Standing> = taken.into_iter().map(|(_, held)| held).collect();
    let refused = found.refused.into_iter().next();
    let refused = refused.map(|(body, check)| Missed { body, passes: 0, of: 0, fails: Some(check) });
    let nearest = if taken.is_empty() { refused.or(found.nearest) } else { None };
    let questions = asker.questions(&taken);
    let bodies = taken.into_iter().map(|s| s.candidate).collect();
    let looked =
        Looked { whole: found.whole, terms: found.terms, steps: found.steps, most: tries.steps, ended: found.ended };
    let hole = Missing::of(loaded, &hole, name_of(p, &all, &hole));
    Ok(Filled { hole, bodies, questions, alike: found.alike, looked, nearest })
}

/// Whom to ask where two bodies differ: what holds the hole, and the rules that come to it.
fn asked(loaded: &Loaded<Checked>, d: DeclRef) -> Vec<DeclRef> {
    const THROUGH: usize = 4;
    let p = &loaded.program.prog;
    let leaning = loaded.index().leaning_on(d);
    let is_through = |r: &DeclRef| *r != d && matches!(r, DeclRef::Rule(_)) && leaning.contains(r);
    [d].into_iter().chain(p.own().filter(is_through).take(THROUGH)).collect()
}

/// A body in the program, and the program with it.
struct Standing {
    candidate: Candidate,
    there: Loaded<Checked>,
    overlay: Overlay,
}

/// Search in the program with every operation as a function beside the hole.
fn look(
    project: &Project,
    unwritten: &Overlay,
    program: &Checked,
    hole: &Hole,
    tries: Tries<'_>,
    takes: &mut Takes<'_>,
) -> Result<Found, String> {
    let p = &program.prog;
    let nothing = || format!("nobody could write a `{}` there", hole.ty.text(p));
    let mut scratch = Scratch::of(program, hole).ok_or_else(nothing)?;
    let file = p.sources.get(hole.at.file).ok_or("the hole is in no file")?;
    let path = project.path_of(&file.path).ok_or("the hole is in no file of the project")?;
    let budget = Budget { steps: tries.steps, bodies: MOST };
    let mut last = "there is always one more that is wrong".to_string();
    for _ in 0..TRIES {
        let mut edits = unwritten.clone();
        edits.insert(path.clone(), Some(format!("{}{}", file.text, scratch.text())));
        match project.check(&edits) {
            Ok(there) => {
                return search(&there.program, &scratch, tries.config, budget, tries.stops, takes).ok_or_else(nothing);
            }
            Err(stopped) => {
                if let Err(why) = scratch.without(stopped.errors()) {
                    last = why;
                    break;
                }
            }
        }
    }
    Err(format!("the operations to look with do not check beside this program: {last}. This is a bug of `fill`"))
}

/// The declaration with `body` in the place of its hole, as an edit.
fn request(p: &Program, hole: &Hole, body: &str) -> Request {
    let info = p.info(hole.decl);
    let (before, after) = (Span { hi: hole.at.lo, ..info.span }, Span { lo: hole.at.hi, ..info.span });
    // Inside something larger what binds less tightly than a call keeps its brackets.
    let is_word = body.chars().all(|c| c.is_alphanumeric() || "_.\"".contains(c));
    let body = if hole.stands == Stands::Inside && !is_word { format!("({body})") } else { body.to_string() };
    let with = [p.snippet(before), &body, p.snippet(after)].concat();
    Request {
        edits: vec![Edit { target: p.qualified(info), base: None, change: Change::Replace { at: None, with } }],
        ..Request::default()
    }
}

/// The program with a body in it that nobody has asked anything yet.
struct There {
    edit: Request,
    program: Loaded<Checked>,
    overlay: Overlay,
}

/// Who holds a body against the whole of the checks.
struct Judge<'a> {
    project: &'a Project,
    unwritten: &'a Overlay,
    p: &'a Program,
    hole: &'a Hole,
    config: Config,
    store: &'a Store,
}

impl Judge<'_> {
    /// The program with the body. `None` when it is none that checks.
    fn there(&self, body: &Body) -> Option<There> {
        let edit = request(self.p, self.hole, &body.text);
        let accepted = accept(self.project, self.unwritten, &edit, self.store).ok()?;
        Some(There { edit, program: accepted.after.ok()?, overlay: accepted.proposal.edits })
    }

    /// The body, if every check that reads it passes with all of its samples; else the first that does not. A check that
    /// comes to another hole, or to a `foreign` body, says nothing. `killers` are the names of the checks that refused
    /// others: they are asked first. The number is of the steps that all of them took.
    fn held(&self, body: &Body, there: There, killers: &mut Vec<String>) -> (Result<Standing, String>, u64) {
        let There { edit, program: there, overlay } = there;
        let q = &there.program.prog;
        let d = q.find_decl(&self.p.qualified(self.p.info(self.hole.decl)));
        let leaning = d.map(|d| there.index().leaning_on(d)).unwrap_or_default();
        let mut runs = Runs::new(&there.program, there.index(), self.config, self.store);
        let (mut checks, mut steps) = (Vec::new(), 0);
        let mut asked: Vec<Check> = checks_of(&there);
        asked.retain(|c| leaning.contains(&c.decl()));
        asked.sort_by_cached_key(|c| !killers.contains(&c.name(q)));
        for check in asked {
            let result = runs.check(check);
            steps += result.took.steps;
            match result.status {
                Status::Pass => checks.push((result.name, result.evidence)),
                Status::Blocked => {}
                Status::Fail => {
                    killers.push(result.name.clone());
                    return (Err(result.name), steps);
                }
            }
        }
        checks.sort_by(|(a, _), (b, _)| a.cmp(b));
        drop(runs);
        let candidate = Candidate { body: body.text.clone(), edit, checks, special: body.special };
        (Ok(Standing { candidate, there, overlay }), steps)
    }
}
