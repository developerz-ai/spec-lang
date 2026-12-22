//! How a declaration is checked: `@cases`, `@given`.

use super::NoteSpec;
use super::args::Takes;

pub(super) const SPECS: &[NoteSpec] = &[
    NoteSpec {
        name: "cases",
        takes: Takes::Clauses("arguments -> value"),
        on: &["fn", "test"],
        means_on: &["fn", "test"],
        repeats: false,
    },
    NoteSpec {
        name: "given",
        takes: Takes::Clauses("place -> value"),
        on: &["test", "law"],
        means_on: &["test", "law"],
        repeats: false,
    },
];
