//! Identity: the name a declaration was first known by, kept when it is renamed or moved.

use crate::{DeclEntry, Index};
use spec_lang_ir::DeclRef;
use std::collections::{BTreeMap, BTreeSet};

/// For each declaration that no longer has its first name, by its name today, its identity.
/// All others are their own names. `spec-lang.lock` keeps the table.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Moves(BTreeMap<String, String>);

impl Moves {
    pub fn new(ids: BTreeMap<String, String>) -> Self {
        Moves(ids)
    }

    /// Name today, identity.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.0.iter().map(|(name, id)| (name.as_str(), id.as_str()))
    }

    /// The identity of the declaration called `name`. An identity is given
    /// once: a new declaration under the first name of a moved one, `m.a`, is `m.a~2`.
    pub fn id_of(&self, name: &str) -> String {
        if let Some(id) = self.0.get(name) {
            return id.clone();
        }
        let taken: BTreeSet<&str> = self.0.values().map(String::as_str).collect();
        let numbered = (2..).map(|n: u32| format!("{name}~{n}"));
        std::iter::once(name.to_string()).chain(numbered).find(|id| !taken.contains(id.as_str())).unwrap_or_default()
    }

    /// Record that the declaration `from` is now called `to`.
    pub fn moved(&mut self, from: &str, to: &str) {
        let id = self.id_of(from);
        self.0.remove(from);
        if id != to {
            self.0.insert(to.to_string(), id);
        }
    }

    /// The moves somebody made with ordinary tools, as (name before, name
    /// after): a declaration that is gone and one that is new say the same,
    /// name the same declarations, and no other pair could be meant. Two
    /// that moved together, each naming the other, are found too.
    pub fn found(before: &Index, after: &Index) -> Vec<(String, String)> {
        let gone = before.decls.iter().filter(|d| after.by_id(&d.id).is_none());
        let new: Vec<&DeclEntry> = after.decls.iter().filter(|d| before.by_id(&d.id).is_none()).collect();
        let mut pairs: Vec<Pair> = gone
            .flat_map(|g| new.iter().filter(|n| n.shape == g.shape).map(move |n| Pair { gone: g, new: n }))
            .collect();
        keep_agreeing(&mut pairs, before, after);
        let only =
            |of: fn(&Pair) -> DeclRef, all: &[Pair], x: &Pair| all.iter().filter(|y| of(y) == of(x)).count() == 1;
        let all = pairs.clone();
        pairs.retain(|x| only(|y| y.gone.r, &all, x) && only(|y| y.new.r, &all, x));
        // A pair may have leaned on one that was ambiguous.
        keep_agreeing(&mut pairs, before, after);
        pairs.into_iter().map(|x| (x.gone.name.clone(), x.new.name.clone())).collect()
    }
}

/// A declaration of the older program that may be one of the newer.
#[derive(Clone, Copy)]
struct Pair<'i> {
    gone: &'i DeclEntry,
    new: &'i DeclEntry,
}

/// Drop every pair whose sides name different declarations, where the two sides of a pair that is left are the same
/// one, until none is dropped.
fn keep_agreeing(pairs: &mut Vec<Pair<'_>>, before: &Index, after: &Index) {
    loop {
        let same: BTreeSet<(DeclRef, DeclRef)> = pairs.iter().map(|x| (x.gone.r, x.new.r)).collect();
        let agree = |&(a, b): &(&DeclRef, &DeclRef)| same.contains(&(*a, *b)) || before.id_of(*a) == after.id_of(*b);
        let count = pairs.len();
        pairs.retain(|x| x.gone.mentions.iter().zip(&x.new.mentions).all(|m| agree(&m)));
        if pairs.len() == count {
            return;
        }
    }
}
