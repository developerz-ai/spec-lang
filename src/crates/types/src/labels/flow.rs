//! What labels a value has, and how it got them.

use spec_lang_ir::LabelSet;
use spec_lang_syntax::Span;
use std::collections::BTreeMap;

/// The bit of the condition a call stands under, among those of the parameters.
const UNDER: u32 = u64::BITS - 1;

/// One label of a value.
#[derive(Clone, Copy, Debug, Default)]
struct One {
    /// It has the label whoever calls.
    has: bool,
    /// The parameters it is made from: it has the label when one of them has.
    params: u64,
    /// How it got the label, in [`Steps`].
    path: Option<usize>,
}

impl One {
    fn join(self, other: One) -> One {
        One { has: self.has || other.has, params: self.params | other.params, path: self.path.or(other.path) }
    }
}

/// The labels of a value in a body, where those of the parameters are the caller's to know.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Flow {
    pii: One,
    secret: One,
}

impl Flow {
    pub(super) const NONE: Flow = {
        let one = One { has: false, params: 0, path: None };
        Flow { pii: one, secret: one }
    };

    /// What has these labels, for the reason `path`.
    pub(super) fn of(set: LabelSet, path: usize) -> Flow {
        let one = |has: bool| One { has, params: 0, path: has.then_some(path) };
        Flow { pii: one(set.pii), secret: one(set.secret) }
    }

    /// The value of the parameter at `i`.
    pub(super) fn param(i: usize) -> Flow {
        // The last ones of a very long list are taken for one.
        let bit = u32::try_from(i).unwrap_or(u32::MAX).min(UNDER - 1);
        Flow::bit(bit)
    }

    /// The condition the call stands under.
    pub(super) fn under() -> Flow {
        Flow::bit(UNDER)
    }

    fn bit(bit: u32) -> Flow {
        let one = One { has: false, params: 1 << bit, path: None };
        Flow { pii: one, secret: one }
    }

    #[must_use]
    pub(super) fn join(self, other: Flow) -> Flow {
        Flow { pii: self.pii.join(other.pii), secret: self.secret.join(other.secret) }
    }

    /// What of it a place that has the labels `known` does not say already.
    #[must_use]
    pub(super) fn without(self, known: LabelSet) -> Flow {
        let one = |x: One, known: bool| if known { One::default() } else { x };
        Flow { pii: one(self.pii, known.pii), secret: one(self.secret, known.secret) }
    }

    /// This value of a body where the body is called: each parameter is what the caller gives for it, `under` what the
    /// call stands under.
    #[must_use]
    pub(super) fn called(self, args: &[Flow], under: Flow) -> Flow {
        let one = |x: One, of: fn(&Flow) -> One| {
            let start = One { has: x.has, params: 0, path: x.path };
            let from = |bit: Flow| x.params & bit.pii.params != 0;
            let given = args.iter().enumerate().filter(|(i, _)| from(Flow::param(*i))).map(|(_, a)| of(a));
            let under = from(Flow::under()).then(|| of(&under));
            given.chain(under).fold(start, One::join)
        };
        Flow { pii: one(self.pii, |f| f.pii), secret: one(self.secret, |f| f.secret) }
    }

    /// The labels it has where nothing is known of a caller.
    pub(super) fn set(self) -> LabelSet {
        LabelSet { pii: self.pii.has, secret: self.secret.has }
    }

    /// The same labels, which came to where they are now by one step more.
    #[must_use]
    pub(super) fn step(self, steps: &mut Steps, at: Span, how: impl Fn() -> String) -> Flow {
        let mut one = |x: One| match x.path {
            Some(before) if x.has => One { path: Some(steps.add(Some(before), at, &how)), ..x },
            _ => x,
        };
        Flow { pii: one(self.pii), secret: one(self.secret) }
    }

    /// How it got `label`.
    pub(super) fn path(self, label: LabelSet) -> Option<usize> {
        if label.secret { self.secret.path } else { self.pii.path }
    }
}

/// Whether two are alike but for how they came about.
impl PartialEq for Flow {
    fn eq(&self, other: &Flow) -> bool {
        let same = |a: One, b: One| (a.has, a.params) == (b.has, b.params);
        same(self.pii, other.pii) && same(self.secret, other.secret)
    }
}

/// Where values with a label went, each step with the one before it.
#[derive(Debug, Default)]
pub(super) struct Steps {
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
    pub(super) fn add(&mut self, before: Option<usize>, at: Span, how: impl Fn() -> String) -> usize {
        *self.known.entry((before, at.file.0, at.lo, at.hi)).or_insert_with(|| {
            self.all.push(Step { before, at, how: how() });
            self.all.len() - 1
        })
    }

    /// The steps up to `last`, the first one first.
    pub(super) fn to(&self, last: Option<usize>) -> Vec<(Span, &str)> {
        let step = |i: &usize| self.all.get(*i).and_then(|s| s.before);
        let mut path: Vec<_> = std::iter::successors(last, step).filter_map(|i| self.all.get(i)).collect();
        path.reverse();
        path.into_iter().map(|s| (s.at, s.how.as_str())).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: LabelSet = LabelSet { pii: false, secret: true };

    #[test]
    fn a_result_has_the_labels_of_the_arguments_it_is_made_from() {
        let body = Flow::param(1);
        assert_eq!(body.called(&[Flow::of(SECRET, 0), Flow::NONE], Flow::NONE).set(), LabelSet::NONE);
        assert_eq!(body.called(&[Flow::NONE, Flow::of(SECRET, 0)], Flow::NONE).set(), SECRET);
        // What a caller does not know of its own parameters it hands on.
        assert_eq!(body.called(&[Flow::NONE, Flow::param(4)], Flow::NONE), Flow::param(4));
    }

    #[test]
    fn a_place_says_its_own_label_of_what_a_parameter_brings_too() {
        assert_eq!(Flow::param(0).without(SECRET).called(&[Flow::of(SECRET, 0)], Flow::NONE).set(), LabelSet::NONE);
    }

    #[test]
    fn parameters_beyond_the_last_bit_share_one() {
        let many: Vec<Flow> = (0..80).map(|i| if i == 79 { Flow::of(SECRET, 0) } else { Flow::NONE }).collect();
        assert_eq!(Flow::param(70).called(&many, Flow::NONE).set(), SECRET);
        assert_eq!(Flow::under().called(&many, Flow::NONE).set(), LabelSet::NONE);
    }
}
