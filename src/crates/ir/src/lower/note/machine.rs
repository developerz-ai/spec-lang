//! What a body costs and where it lives: `@alloc`, `@mmio`, `@place`, `@memo`.

use super::NoteSpec;

pub(super) const SPECS: &[NoteSpec] = &[
    NoteSpec { name: "alloc", on: &["fn", "rule", "task"], means_on: &[], repeats: false },
    NoteSpec { name: "mmio", on: &["layout"], means_on: &[], repeats: false },
    NoteSpec { name: "place", on: &["app", "rule", "state"], means_on: &[], repeats: false },
    NoteSpec { name: "memo", on: &["fn"], means_on: &[], repeats: false },
];
