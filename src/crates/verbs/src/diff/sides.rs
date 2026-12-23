//! The two programs of a `diff`: each a folder, a file or a commit.

use super::Which;
use crate::reply::Reply;
use crate::{Loaded, Overlay, Project, Stopped};
use spec_lang_types::Checked;
use std::path::Path;

/// Two programs that check, and what somebody calls each.
#[derive(Debug)]
pub struct Sides {
    pub names: [String; 2],
    pub loaded: [Loaded<Checked>; 2],
    pub projects: [Project; 2],
    /// What the new one has that its files do not.
    pub unwritten: Overlay,
}

/// Why there are no two programs.
#[derive(Debug)]
pub enum NoSides {
    /// The words name none.
    Asked(String),
    /// One of them has errors.
    Stopped(Which, Box<Stopped>),
}

/// The programs that `old` and `new` name. What is there on disk, seen from the directory `from`, is a path; anything
/// else is a commit of the project `here`, or of the one the other names. Without `new` it is the project as it is, with
/// `unwritten`.
pub fn sides(here: &Path, from: &Path, old: &str, new: Option<&str>, unwritten: &Overlay) -> Result<Sides, NoSides> {
    let path = |word: &str| Some(from.join(word)).filter(|p| p.exists());
    let (a, b) = (path(old), new.and_then(path));
    // A commit is of the project that is named beside it.
    let home = match (&a, &b) {
        (None, Some(b)) => b.clone(),
        (Some(a), None) if new.is_some() => a.clone(),
        _ => here.to_path_buf(),
    };
    let open = |which, path: &Path| Project::open(path).map_err(|s| NoSides::Stopped(which, Box::new(s)));
    let at = |which, rev: &str| {
        let project = open(which, &home)?;
        project.at(rev).map_err(|why| NoSides::Asked(format!("`{rev}` is no path, and as a commit: {why}")))
    };
    let none = Overlay::new();
    let (old_project, old_name) = match &a {
        Some(path) => (open(Which::Old, path)?, old.to_string()),
        None => at(Which::Old, old).map(|(p, commit)| (p, named(old, &commit)))?,
    };
    let (new_project, new_name, edits) = match (new, &b) {
        (Some(new), Some(path)) => (open(Which::New, path)?, new.to_string(), &none),
        (Some(new), None) => at(Which::New, new).map(|(p, commit)| (p, named(new, &commit), &none))?,
        (None, _) => {
            let name = if unwritten.is_empty() { "the files as they are" } else { "the edits, not written yet" };
            (open(Which::New, here)?, name.to_string(), unwritten)
        }
    };
    let check = |which, p: &Project, edits: &Overlay| p.check(edits).map_err(|s| NoSides::Stopped(which, Box::new(s)));
    let loaded = [check(Which::Old, &old_project, &none)?, check(Which::New, &new_project, edits)?];
    let (projects, unwritten) = ([old_project, new_project], edits.clone());
    Ok(Sides { names: [old_name, new_name], loaded, projects, unwritten })
}

/// `HEAD~1 (5cbb545)`.
fn named(rev: &str, commit: &str) -> String {
    let short = commit.get(..7).unwrap_or(commit);
    if commit.starts_with(rev) { short.into() } else { format!("{rev} ({short})") }
}

impl NoSides {
    /// Which side is at fault, in words.
    pub fn whose(&self) -> &'static str {
        match self {
            NoSides::Asked(_) => "",
            NoSides::Stopped(Which::Old, _) => "the old program has errors",
            NoSides::Stopped(Which::New, _) => "the new program has errors",
        }
    }

    pub fn reply(&self, verb: &'static str) -> Reply {
        let (side, reply) = match self {
            NoSides::Asked(why) => return Reply::none(verb, why),
            NoSides::Stopped(Which::Old, stopped) => ("old", stopped.reply(verb)),
            NoSides::Stopped(Which::New, stopped) => ("new", stopped.reply(verb)),
        };
        reply.with("side", side)
    }
}
