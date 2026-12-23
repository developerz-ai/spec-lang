//! The checks of a declaration, for whoever shows them and runs none.

use spec_lang_ir::{DeclRef, Program};
use spec_lang_testing::{Kind, checks_of};

/// A check, known without running it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Check {
    pub name: String,
    pub kind: Kind,
    /// The row as it is written, for a row of a table.
    pub row: Option<String>,
}

/// The checks `d` has, in the order a report lists them.
pub fn of(p: &Program, d: DeclRef) -> Vec<Check> {
    let one = |c: spec_lang_testing::Check| Check {
        name: c.name(p),
        kind: c.kind(),
        row: (c.kind() == Kind::Case).then(|| c.label(p)),
    };
    checks_of(p, d).into_iter().map(one).collect()
}
