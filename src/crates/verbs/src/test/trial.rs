//! A program with one piece of its text another, and what its checks say then.

use super::choice::{all, keys};
use crate::{Loaded, Overlay, Project};
use spec_lang_cache::{Runs, Store};
use spec_lang_ident::Hash;
use spec_lang_mutate::Mutant;
use spec_lang_testing::{Check, CheckResult, Config, Status};
use spec_lang_types::Checked;
use std::collections::{BTreeMap, BTreeSet};

/// The program without a change, and how changed ones are tried: on one thread each, their results kept apart.
pub(super) struct Trial<'a> {
    pub(super) project: &'a Project,
    pub(super) base: &'a Loaded<Checked>,
    pub(super) config: Config,
    pub(super) store: Store,
    keys: BTreeMap<Check, Hash>,
}

impl<'a> Trial<'a> {
    pub(super) fn of(project: &'a Project, base: &'a Loaded<Checked>, config: Config, store: &Store) -> Self {
        let config = Config { jobs: 1, digests: false, ..config };
        Trial { project, base, config, store: store.trials(), keys: keys(base, &config) }
    }

    /// `None` when what comes out is no program.
    pub(super) fn load(&self, m: &Mutant) -> Option<Loaded<Checked>> {
        let file = self.base.program.prog.sources.get(m.span.file)?;
        let path = self.project.path_of(&file.path)?;
        self.project.check(&Overlay::from([(path, Some(m.apply(&file.text)?))])).ok()
    }

    /// The checks of a changed program that could say something else than without the change, the quick kinds first.
    pub(super) fn touched(&self, changed: &Loaded<Checked>) -> Vec<Check> {
        let known: BTreeSet<&Hash> = self.keys.values().collect();
        let now = keys(changed, &self.config);
        let differs = |c: &Check| now.get(c).is_none_or(|key| !known.contains(key));
        let mut touched: Vec<Check> = all(changed).into_iter().filter(differs).collect();
        touched.sort_by_key(|c| c.kind());
        touched
    }

    pub(super) fn runs<'p>(&'p self, changed: &'p Loaded<Checked>, digests: bool) -> Runs<'p> {
        Runs::new(&changed.program, changed.index(), Config { digests, ..self.config }, &self.store)
    }
}

pub(super) fn is_red(c: &CheckResult) -> bool {
    !(c.status == Status::Pass || c.blocked_by_foreign())
}
