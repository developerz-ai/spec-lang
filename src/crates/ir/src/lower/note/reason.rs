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
            "task",
            "event",
            "flow",
            "test",
            "law",
            "app",
            "note",
            "kind",
            "handler",
            "operation",
            "layout",
        ],
        repeats: false,
    },
    // Of a task: that its steps are safe to do again.
    NoteSpec { name: "assume", takes: Takes::Text, on: &["*"], means_on: &["task"], repeats: false },
];
