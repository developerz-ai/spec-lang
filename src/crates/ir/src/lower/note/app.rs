//! What an app is built for: `@target`.

use super::NoteSpec;
use super::args::Takes;

pub(super) const SPECS: &[NoteSpec] = &[NoteSpec {
    name: "target",
    takes: Takes::Word("the name of a backend"),
    on: &["app"],
    means_on: &["app"],
    repeats: false,
}];
