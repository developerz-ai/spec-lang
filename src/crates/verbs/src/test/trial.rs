//! A program with one piece of its text another, and what its checks say then.

use super::choice::{all, keys};
use crate::{Loaded, Overlay, Project};
use spec_lang_cache::{Runs, Store};
use spec_lang_diag::Edit;
use spec_lang_ident::Hash;
use spec_lang_mutate::Mutant;
use spec_lang_testing::{Allowance, Check, CheckResult, Config, Status};
use spec_lang_types::Checked;
use spec_lang_world::Weight;
use spec_lang_world::parallel::{RunResult, Tally, decide};
use std::collections::{BTreeMap, BTreeSet};

/// What the checks of one changed program may take. A change can make a loop that has no end.
pub(crate) const ALLOWED: Allowance = Allowance { together: 100_000_000, each: 1_000_000 };

/// `allowed`, and no run may take more than twenty times the steps of the `longest` there is without a change. Where
/// that one takes most of what is allowed, a run may take twice as much as it.
pub(crate) fn like(longest: u64, allowed: Allowance) -> Allowance {
    let each = longest.saturating_mul(20).max(10_000);
    Allowance { each: each.min(allowed.each.max(longest.saturating_mul(2))), ..allowed }
}

/// The program without a change, and how changed ones are tried: on one thread each, their results kept apart.
pub(crate) struct Trial<'a> {
    pub(crate) project: &'a Project,
    pub(crate) base: &'a Loaded<Checked>,
    pub(crate) config: Config,
    /// The threads there are for all of them.
    pub(crate) jobs: usize,
    pub(crate) store: Store,
    keys: BTreeMap<Check, Hash>,
    /// The evaluation steps in whose time a program of this size is loaded, more or less: a budget that counts steps
    /// alone would let a search of many short runs load programs for as long as it likes.
    pub(crate) loading: u64,
    /// How often the checks of a program were begun.
    #[cfg(test)]
    pub(crate) begun: std::sync::atomic::AtomicUsize,
}

impl<'a> Trial<'a> {
    pub(crate) fn of(project: &'a Project, base: &'a Loaded<Checked>, config: Config, store: &Store) -> Self {
        let jobs = config.jobs;
        let config = Config { jobs: 1, digests: false, verdict_only: true, ..config };
        let p = &base.program.prog;
        let text = |d| p.info(d).span;
        let bytes: u64 = p.own().map(text).map(|at| u64::from(at.hi - at.lo)).sum();
        Trial {
            project,
            base,
            config,
            jobs,
            store: store.trials(),
            keys: keys(base, &config),
            loading: 20_000 + 4 * bytes,
            #[cfg(test)]
            begun: std::sync::atomic::AtomicUsize::default(),
        }
    }

    /// `None` when what comes out is no program.
    pub(crate) fn load(&self, m: &Mutant) -> Option<Loaded<Checked>> {
        self.project.check_known(&self.overlay(m)?, &self.store).ok()
    }

    /// The program with an edit, `None` when that is none.
    pub(crate) fn with(&self, e: &Edit) -> Option<Loaded<Checked>> {
        let file = self.base.program.prog.sources.get(e.span.file)?;
        let (before, after) = (file.text.get(..e.span.lo as usize)?, file.text.get(e.span.hi as usize..)?);
        let edited = Overlay::from([(self.project.path_of(&file.path)?, Some([before, &e.text, after].concat()))]);
        self.project.check_known(&edited, &self.store).ok()
    }

    /// The change as an unwritten edit.
    pub(crate) fn overlay(&self, m: &Mutant) -> Option<Overlay> {
        let file = self.base.program.prog.sources.get(m.span.file)?;
        Some(Overlay::from([(self.project.path_of(&file.path)?, Some(m.apply(&file.text)?))]))
    }

    /// The checks of a changed program that could say something else than without the change, the quick kinds first.
    pub(crate) fn touched(&self, changed: &Loaded<Checked>) -> Vec<Check> {
        let known: BTreeSet<&Hash> = self.keys.values().collect();
        let now = keys(changed, &self.config);
        let differs = |c: &Check| now.get(c).is_none_or(|key| !known.contains(key));
        let mut touched: Vec<Check> = all(changed).into_iter().filter(differs).collect();
        touched.sort_by_key(|c| c.kind());
        touched
    }

    /// `judge` of each item, on as many threads, in the order of the items.
    pub(crate) fn each<T: Sync, R: Send>(items: &[T], jobs: usize, judge: impl Fn(&T) -> R + Sync) -> Vec<R> {
        let count = u32::try_from(items.len()).unwrap_or(u32::MAX);
        let one = |(): &mut (), i: u32| {
            let judged = items.get(i as usize).map(&judge);
            RunResult::<(), InOrder<R>> { tally: InOrder(judged.into_iter().collect()), failure: None, record: None }
        };
        decide(count, jobs, |()| Weight::Failed, || (), one).tally.0
    }

    pub(crate) fn runs<'p>(&'p self, changed: &'p Loaded<Checked>, config: Config, steps: Allowance) -> Runs<'p> {
        #[cfg(test)]
        self.begun.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Runs::allowed(&changed.program, changed.index(), config, &self.store, steps)
    }
}

struct InOrder<R>(Vec<R>);

impl<R> Default for InOrder<R> {
    fn default() -> Self {
        InOrder(Vec::new())
    }
}

impl<R: Send> Tally for InOrder<R> {
    fn add(&mut self, later: Self) {
        self.0.extend(later.0);
    }
}

pub(crate) fn is_red(c: &CheckResult) -> bool {
    !(c.status == Status::Pass || c.blocked_by_foreign())
}
