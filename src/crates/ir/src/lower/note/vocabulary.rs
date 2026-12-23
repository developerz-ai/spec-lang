//! Notes about notes, and the notes a library declares: `@allows`.

use super::NoteSpec;

pub(super) const SPECS: &[NoteSpec] = &[NoteSpec { name: "allows", on: &["note"], means_on: &[], repeats: false }];

/// The kinds a library's note may stand on that this toolchain keeps as data.
pub(super) const LIBRARY_KINDS: &[&str] = &["app"];
