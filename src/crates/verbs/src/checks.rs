//! What a check is called: its declaration, and for a row of a `@cases` table the declaration and the row,
//! `todo.board.add case[0]`. The LIR evaluator and every printed program use the same names.

use spec_lang_ir::{Case, DeclRef, Program};
use spec_lang_testing::{CheckResult, Kind};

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
    let one = |name: String, kind: Kind| vec![Check { name, kind, row: None }];
    let name = p.qualified(p.info(d));
    let (cases, whole): (&[Case], Option<Kind>) = match d {
        DeclRef::Fn(f) => (&p.func(f).cases, None),
        DeclRef::Test(t) => {
            let test = p.test(t);
            (&test.cases, Some(if test.params.is_empty() { Kind::Test } else { Kind::Property }))
        }
        DeclRef::Law(_) => (&[], Some(Kind::Law)),
        _ => (&[], None),
    };
    if cases.is_empty() {
        return whole.map_or_else(Vec::new, |kind| one(name, kind));
    }
    let row = |(i, case): (usize, &Case)| Check {
        name: row(&name, i),
        kind: Kind::Case,
        row: Some(p.snippet(case.span).lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ")),
    };
    cases.iter().enumerate().map(row).collect()
}

/// The names of the checks of a report, in its order.
pub fn names(checks: &[CheckResult]) -> Vec<String> {
    let mut next = (String::new(), 0);
    let name = |c: &CheckResult| {
        if c.kind != Kind::Case {
            return c.decl.clone();
        }
        if next.0 != c.decl {
            next = (c.decl.clone(), 0);
        }
        next.1 += 1;
        row(&c.decl, next.1 - 1)
    };
    checks.iter().map(name).collect()
}

fn row(decl: &str, i: usize) -> String {
    format!("{decl} case[{i}]")
}
