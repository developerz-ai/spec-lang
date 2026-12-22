//! Why a declaration is as it is: `@why`, `@assume`.

use super::NoteSpec;
use super::args::Takes;

pub(super) const SPECS: &[NoteSpec] = &[
    NoteSpec {
        name: "why",
        takes: Takes::Text,
        on: &["*"],
        means_on: &[
            "type",
            "const",
            "state",
            "fn",
            "rule",
            "event",
            "test",
            "law",
            "app",
            "note",
            "handler",
            "operation",
        ],
        repeats: false,
    },
    NoteSpec { name: "assume", takes: Takes::Text, on: &["*"], means_on: &[], repeats: false },
];
