//! Who may call, and from where: `@access`, `@edge`.

use super::NoteSpec;
use super::args::Takes;

pub(super) const SPECS: &[NoteSpec] = &[
    NoteSpec {
        name: "access",
        takes: Takes::Clauses("condition else Error"),
        on: &["rule", "task", "entity"],
        means_on: &[],
        repeats: true,
    },
    NoteSpec {
        name: "edge",
        takes: Takes::Args { first: Some("a move `A -> B`"), named: &["via", "by", "after"] },
        on: &["flow"],
        means_on: &[],
        repeats: true,
    },
];
