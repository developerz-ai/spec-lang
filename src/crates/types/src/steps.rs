//! Where a value went that not everybody may have, for whoever is told that it went too far.

use spec_lang_syntax::Span;
use std::collections::BTreeMap;

/// Each step with the one before it.
#[derive(Debug, Default)]
pub(crate) struct Steps {
    all: Vec<Step>,
    /// A body is read again until nothing changes: a step is known by where it is and what was before it.
    known: BTreeMap<(Option<usize>, u32, u32, u32), usize>,
}

#[derive(Debug)]
struct Step {
    before: Option<usize>,
    at: Span,
    how: String,
}

impl Steps {
    pub(crate) fn add(&mut self, before: Option<usize>, at: Span, how: impl Fn() -> String) -> usize {
        *self.known.entry((before, at.file.0, at.lo, at.hi)).or_insert_with(|| {
            self.all.push(Step { before, at, how: how() });
            self.all.len() - 1
        })
    }

    /// The steps up to `last`, the last one first.
    fn back(&self, last: Option<usize>) -> impl Iterator<Item = usize> {
        std::iter::successors(last, |i| self.all.get(*i).and_then(|s| s.before))
    }

    /// Whether what came to `last` did so by `step`.
    pub(crate) fn passes(&self, last: Option<usize>, step: usize) -> bool {
        self.back(last).any(|i| i == step)
    }

    /// The steps up to `last`, the first one first.
    pub(crate) fn to(&self, last: Option<usize>) -> Vec<(Span, &str)> {
        let mut path: Vec<_> = self.back(last).filter_map(|i| self.all.get(i)).collect();
        path.reverse();
        path.into_iter().map(|s| (s.at, s.how.as_str())).collect()
    }
}
