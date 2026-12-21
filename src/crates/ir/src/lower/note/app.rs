//! What an app is built for: `@target`.

use super::NoteSpec;

pub(super) const SPECS: &[NoteSpec] = &[NoteSpec { name: "target", on: &["app"], means_on: &["app"], repeats: false }];
