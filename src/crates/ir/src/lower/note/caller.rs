//! Who may call, and from where: `@access`, `@edge`.

use super::NoteSpec;

pub(super) const SPECS: &[NoteSpec] = &[
    NoteSpec { name: "access", on: &["rule", "task", "entity"], means_on: &[], repeats: true },
    NoteSpec { name: "edge", on: &["flow"], means_on: &[], repeats: true },
];
