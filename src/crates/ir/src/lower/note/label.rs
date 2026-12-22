//! What data is, wherever it flows: `@pii`, `@secret`, `@tenant`.

use super::NoteSpec;
use super::args::Takes;

pub(super) const SPECS: &[NoteSpec] = &[
    NoteSpec { name: "pii", takes: Takes::Nothing, on: &["type", "state"], means_on: &[], repeats: false },
    NoteSpec { name: "secret", takes: Takes::Nothing, on: &["type", "state"], means_on: &[], repeats: false },
    NoteSpec {
        name: "tenant",
        takes: Takes::one("whose it is"),
        on: &["type", "state", "rule"],
        means_on: &[],
        repeats: false,
    },
];
