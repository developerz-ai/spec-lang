//! Notes about notes: `@allows`.

use super::NoteSpec;
use super::args::Takes;

pub(super) const SPECS: &[NoteSpec] = &[NoteSpec {
    name: "allows",
    takes: Takes::Clauses("kind"),
    on: &["note", "kind"],
    means_on: &["note", "kind"],
    repeats: false,
}];
