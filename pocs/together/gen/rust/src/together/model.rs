//! Module `together.model`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R, Show};
use std::collections::BTreeSet;

/// a person at a keyboard: every one has a number of their own, and that is all they agree on beforehand
///
/// Type `together.model.Site`, `together/model.slg:3`.
/// Checked against `Int where self >= 1` wherever a value of it is given.
pub type Site = Int;

/// the changes of one site are counted from 1, without a gap
///
/// Type `together.model.No`, `together/model.slg:6`.
/// Checked against `Int where self >= 1` wherever a value of it is given.
pub type No = Int;

/// which change: no two have the same name, though nobody hands the names out
///
/// Record `together.model.Name`, `together/model.slg:9`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Name {
    pub by: Int,
    pub no: Int,
}

impl Show for Name {
    fn show(&self) -> String {
        rt::show::record("Name", &[("by", self.by.show()), ("no", self.no.show())])
    }
}

impl Name {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(by: Int, no: Int) -> R<Self> {
        rt::claim(crate::conform::site(&by)?, "field `by`")?;
        rt::claim(crate::conform::no(&no)?, "field `no`")?;
        Ok(Name { by, no })
    }
}

/// one character for ever: the change that typed it, and its place among what that change typed
///
/// Record `together.model.Key`, `together/model.slg:12`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Key {
    pub of: Name,
    pub nth: Int,
}

impl Show for Key {
    fn show(&self) -> String {
        rt::show::record("Key", &[("of", self.of.show()), ("nth", self.nth.show())])
    }
}

impl Key {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(of: Name, nth: Int) -> R<Self> {
        rt::claim(crate::conform::int_where2(&nth)?, "field `nth`")?;
        Ok(Key { of, nth })
    }
}

/// one character. Between which two it was typed is written down once and never changes; who erased it is only added to
///
/// Record `together.model.Cell`, `together/model.slg:15`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Cell {
    pub key: Key,
    pub char: String,
    pub after: Opt<Key>,
    pub before: Opt<Key>,
    pub erased_by: BTreeSet<Name>,
}

impl Show for Cell {
    fn show(&self) -> String {
        rt::show::record(
            "Cell",
            &[
                ("key", self.key.show()),
                ("char", self.char.show()),
                ("after", self.after.show()),
                ("before", self.before.show()),
                ("erased_by", self.erased_by.show()),
            ],
        )
    }
}

impl Cell {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(
        key: Key,
        char: String,
        after: Opt<Key>,
        before: Opt<Key>,
        erased_by: Option<BTreeSet<Name>>,
    ) -> R<Self> {
        rt::claim(crate::conform::text_where3(&char)?, "field `char`")?;
        let erased_by = erased_by.unwrap_or_default();
        Ok(Cell {
            key,
            char,
            after,
            before,
            erased_by,
        })
    }
}

/// what one person did at once: some characters erased, and some typed in their place; or one of that taken back
///
/// Sum `together.model.Act`, `together/model.slg:24`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Act {
    Edit { erased: Vec<Key>, typed: String, after: Opt<Key>, before: Opt<Key> },
    Undo { no: Int },
    Redo { no: Int },
}

impl Show for Act {
    fn show(&self) -> String {
        match self {
            Act::Edit { erased, typed, after, before } => {
                rt::show::record(
                    "Edit",
                    &[
                        ("erased", erased.show()),
                        ("typed", typed.show()),
                        ("after", after.show()),
                        ("before", before.show()),
                    ],
                )
            }
            Act::Undo { no } => rt::show::record("Undo", &[("no", no.show())]),
            Act::Redo { no } => rt::show::record("Redo", &[("no", no.show())]),
        }
    }
}

impl Act {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new_undo(no: Int) -> R<Self> {
        rt::claim(crate::conform::no(&no)?, "field `no`")?;
        Ok(Act::Undo { no })
    }
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new_redo(no: Int) -> R<Self> {
        rt::claim(crate::conform::no(&no)?, "field `no`")?;
        Ok(Act::Redo { no })
    }
}

/// what goes over the wire
///
/// Record `together.model.Change`, `together/model.slg:30`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Change {
    pub name: Name,
    pub act: Act,
}

impl Show for Change {
    fn show(&self) -> String {
        rt::show::record(
            "Change",
            &[("name", self.name.show()), ("act", self.act.show())],
        )
    }
}

/// The claim `self >= 1`.
pub fn site_holds(self_: Int) -> R<bool> {
    Ok(self_ >= 1)
}

/// The claim `self >= 1`.
pub fn no_holds(self_: Int) -> R<bool> {
    Ok(self_ >= 1)
}

/// The claim `self >= 0`.
pub fn claim2(self_: Int) -> R<bool> {
    Ok(self_ >= 0)
}

/// The claim `self.size == 1`.
pub fn claim3(self_: &str) -> R<bool> {
    Ok(rt::text::size(self_) == 1)
}
