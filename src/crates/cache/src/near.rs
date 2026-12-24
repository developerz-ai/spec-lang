//! How near a check is to what was changed: whoever has just written a line wants to know first what it broke.
//!
//! What was changed is what is not as it was when the project was last green, so a mistake that nobody has mended yet
//! stays near. The declarations of that state are kept by the directory of the project. Nothing but the order of the
//! checks hangs on them, so no key covers them and any toolchain may read what another one wrote.

use crate::{Cache, Keys, Shelf};
use spec_lang_ident::{Hash, Index};
use spec_lang_ir::Program;
use spec_lang_testing::Check;
use spec_lang_wire::{Json, Object, sha256};
use std::path::{Path, absolute};

pub(crate) struct Near<'a> {
    index: &'a Index,
    /// Where the last green state is kept, and that of now.
    green: Option<(&'a Cache, Hash)>,
    now: Json,
    is_as_green: bool,
    /// Of each declaration, by its place in the index, how many names lead from it to one that was changed.
    steps: Vec<Option<u32>>,
}

impl<'a> Near<'a> {
    pub(crate) fn of(p: &Program, index: &'a Index, cache: Option<&'a Cache>) -> Self {
        let green = cache.zip(home(p)).map(|(cache, home)| (cache, Hash(sha256(&[home.as_bytes()]))));
        let was = green.as_ref().and_then(|(cache, at)| cache.get(Shelf::Green, at));
        let now = index.decls.iter().fold(Object::new(), |all, d| all.set(&d.id, d.body.to_string())).into();
        let changed = |(d, was): (&spec_lang_ident::DeclEntry, &Json)| {
            was.get(&d.id).and_then(Json::as_str) != Some(d.body.to_string().as_str())
        };
        let changed: Vec<usize> = match &was {
            Some(was) => (0..).zip(&index.decls).filter(|(_, d)| changed((*d, was))).map(|(at, _)| at).collect(),
            // Of a project that was never green, or has moved, nobody knows.
            None => Vec::new(),
        };
        Near { index, green, is_as_green: was.as_ref() == Some(&now), now, steps: index.steps_to(&changed) }
    }

    /// The fewer, the nearer; those that no name leads to come last. What a law draws on without a name is one step more.
    pub(crate) fn steps(&self, keys: &Keys<'_>, check: Check) -> u32 {
        let of = |d| self.index.place(d).and_then(|at| self.steps[at]);
        let unnamed = keys.roots(check).into_iter().filter_map(of).min().map(|steps| steps + 1);
        of(check.decl()).into_iter().chain(unnamed).min().unwrap_or(u32::MAX)
    }

    /// Every check of the project as it is now has ended, and none is red.
    pub(crate) fn was_green(self) {
        if let Some((cache, at)) = self.green.filter(|_| !self.is_as_green) {
            cache.put(Shelf::Green, &at, self.now);
        }
    }
}

/// The directory that the files of the project are in; `None` for a program that is on no disk.
fn home(p: &Program) -> Option<String> {
    let own = p.modules.iter().skip(1).find(|m| m.library.is_none() && !m.path.is_empty())?;
    let mut dir = Path::new(&own.path);
    for _ in own.name.split('.') {
        dir = dir.parent()?;
    }
    Some(absolute(dir).ok()?.to_string_lossy().into_owned())
}
