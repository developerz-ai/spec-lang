//! What data is, wherever it flows: `@pii`, `@secret`, `@tenant`.

use super::NoteSpec;

pub(super) const SPECS: &[NoteSpec] = &[
    NoteSpec { name: "pii", on: &["type", "state"], means_on: &[], repeats: false },
    NoteSpec { name: "secret", on: &["type", "state"], means_on: &[], repeats: false },
    NoteSpec { name: "tenant", on: &["type", "state", "rule"], means_on: &[], repeats: false },
];
