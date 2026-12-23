//! What a check of the program before says of the program as it is now: whoever takes a check out or writes it anew may
//! have done so because the program does not pass it any more.

use crate::edit::{Change, Edit, propose};
use crate::pin::only;
use crate::test::Trial;
use crate::{Loaded, Overlay, Project};
use spec_lang_diag::Diag;
use spec_lang_ir::{DeclRef, Program};
use spec_lang_testing::{Check, Config, Runner, Status, checks_of};
use spec_lang_types::Checked;

/// A law, a test or a table as it was, put into the program as it is.
pub(super) struct Old {
    /// Where it goes: the module, when nothing of it is there any more, else what it is now.
    pub(super) to: String,
    /// Its text: a declaration, or its notes `@cases`.
    pub(super) text: String,
    /// The declaration it is, or that it is a note of, by its name there and then.
    pub(super) name: String,
    pub(super) goes: Goes,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Goes {
    /// Beside what is there.
    In,
    /// In the place of what it is now.
    Over,
}

/// What came of asking it, for each row of a table.
#[derive(Clone, Debug)]
pub(super) enum Kept {
    /// The program does still what it asks for, as far as was looked.
    Holds,
    Broken(Box<Diag>),
    /// It is no check of this program, and why.
    Unfit(String),
}

/// Ask all of them of the program that `project` is.
pub(super) fn ask(project: &Project, all: &[Old], config: Config) -> Vec<Vec<Kept>> {
    let alone = Config { jobs: 1, ..config };
    Trial::each(all, config.jobs, |old| old.ask(project, alone))
}

impl Old {
    fn ask(&self, project: &Project, config: Config) -> Vec<Kept> {
        let with = self.text.clone();
        let change = match self.goes {
            Goes::In => Change::Add { place: None, with },
            Goes::Over => Change::Replace { at: None, with },
        };
        let request = only(Edit { target: self.to.clone(), base: None, change });
        let made = match propose(project, &Overlay::new(), &request) {
            Ok(made) => project.check(&made.edits),
            Err(refused) => return vec![unfit(&refused.errors)],
        };
        let there = match &made {
            Ok(there) => there,
            Err(stopped) => return vec![unfit(stopped.errors())],
        };
        let p = &there.program.prog;
        let checks = self.found(p).map(|d| checks_of(p, d)).unwrap_or_default();
        checks.into_iter().map(|check| judged(there, check, config)).collect()
    }

    fn found(&self, p: &Program) -> Option<DeclRef> {
        p.own().find(|d| p.qualified(p.info(*d)) == self.name)
    }
}

fn judged(there: &Loaded<Checked>, check: Check, config: Config) -> Kept {
    let result = Runner::new(&there.program, config).check(check).check;
    match (result.status, result.diag) {
        (Status::Pass, _) => Kept::Holds,
        (Status::Fail, Some(d)) => Kept::Broken(Box::new(d)),
        (_, d) => unfit(d.as_slice()),
    }
}

fn unfit(errors: &[Diag]) -> Kept {
    Kept::Unfit(errors.first().map_or_else(|| "it does not run".to_string(), |d| d.message.clone()))
}
