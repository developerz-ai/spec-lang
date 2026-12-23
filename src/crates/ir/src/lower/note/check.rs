//! How a declaration is checked: `@cases`, `@given`.

use super::NoteSpec;

pub(super) const SPECS: &[NoteSpec] = &[
    NoteSpec { name: "cases", on: &["fn", "test"], means_on: &["fn", "test"], repeats: false },
    NoteSpec { name: "given", on: &["test"], means_on: &["test"], repeats: false },
];
