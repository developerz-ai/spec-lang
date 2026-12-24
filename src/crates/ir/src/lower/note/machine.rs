//! What a body costs and where it lives: `@alloc`, `@mmio`, `@place`, `@memo`.

use super::NoteSpec;
use super::args::Takes;

pub(super) const SPECS: &[NoteSpec] = &[
    NoteSpec {
        name: "alloc",
        takes: Takes::Word("`none`"),
        on: &["fn", "rule", "task"],
        means_on: &["fn", "rule"],
        repeats: false,
    },
    NoteSpec { name: "mmio", takes: Takes::one("an address"), on: &["layout"], means_on: &["layout"], repeats: false },
    NoteSpec {
        name: "place",
        takes: Takes::Word("the name of a place"),
        on: &["app", "rule", "state"],
        means_on: &[],
        repeats: false,
    },
    NoteSpec {
        name: "memo",
        takes: Takes::Args { first: None, named: &["size"] },
        on: &["fn"],
        means_on: &["fn"],
        repeats: false,
    },
];
