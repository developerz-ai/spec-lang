//! What labels a value has, and how it got them.

use crate::steps::Steps;
use spec_lang_ir::LabelSet;
use spec_lang_syntax::Span;

/// The bit of the condition a call stands under, among those of the parameters.
const UNDER: u32 = u64::BITS - 1;

/// One label of a value.
#[derive(Clone, Copy, Debug, Default)]
struct One {
    /// It has the label whoever calls.
    has: bool,
    /// The parameters it is made from: it has the label when one of them has.
    params: u64,
    /// The parameters of which all is looked at, and only the caller knows their type: it has the label when something in
    /// one has.
    whole: u64,
    /// How it got the label, in [`Steps`].
    path: Option<usize>,
}

impl One {
    fn join(self, other: One) -> One {
        One {
            has: self.has || other.has,
            params: self.params | other.params,
            whole: self.whole | other.whole,
            path: self.path.or(other.path),
        }
    }
}

/// The labels of a value in a body, where those of the parameters are the caller's to know.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Flow {
    pii: One,
    secret: One,
    /// The labels of what is in the value, for a body to which its type is a letter: `@pii`, `@secret`.
    held: (One, One),
}

impl Flow {
    pub(super) const NONE: Flow = {
        let one = One { has: false, params: 0, whole: 0, path: None };
        Flow { pii: one, secret: one, held: (one, one) }
    };

    /// What has these labels, for the reason `path`.
    pub(super) fn of(set: LabelSet, path: usize) -> Flow {
        let one = |has: bool| One { has, path: has.then_some(path), ..One::default() };
        Flow { pii: one(set.pii), secret: one(set.secret), ..Flow::NONE }
    }

    /// The value of the parameter at `i`.
    pub(super) fn param(i: usize) -> Flow {
        // The last ones of a very long list are taken for one.
        let bit = u32::try_from(i).unwrap_or(u32::MAX).min(UNDER - 1);
        let inside = One { whole: 1 << bit, ..One::default() };
        Flow { held: (inside, inside), ..Flow::bit(bit) }
    }

    /// The condition the call stands under.
    pub(super) fn under() -> Flow {
        Flow::bit(UNDER)
    }

    fn bit(bit: u32) -> Flow {
        let one = One { params: 1 << bit, ..One::default() };
        Flow { pii: one, secret: one, ..Flow::NONE }
    }

    /// The labels of what is in this value, where its type is only a letter here.
    pub(super) fn inside(self) -> Flow {
        Flow { pii: self.held.0, secret: self.held.1, ..self }
    }

    /// This value where it is known what is in it: `inside` has the labels of that.
    #[must_use]
    pub(super) fn holding(self, inside: Flow) -> Flow {
        Flow { held: (inside.pii, inside.secret), ..self }
    }

    #[must_use]
    pub(super) fn join(self, other: Flow) -> Flow {
        let held = (self.held.0.join(other.held.0), self.held.1.join(other.held.1));
        Flow { pii: self.pii.join(other.pii), secret: self.secret.join(other.secret), held }
    }

    /// What of it a place that has the labels `known` does not say already.
    #[must_use]
    pub(super) fn without(self, known: LabelSet) -> Flow {
        let one = |x: One, known: bool| if known { One::default() } else { x };
        Flow { pii: one(self.pii, known.pii), secret: one(self.secret, known.secret), ..self }
    }

    /// This value of a body where the body is called: each parameter is what the caller gives for it, `under` what the
    /// call stands under.
    #[must_use]
    pub(super) fn called(self, args: &[Flow], under: Flow) -> Flow {
        let one = |x: One, of: fn(&Flow) -> One, held: fn(&Flow) -> One| {
            let start = One { has: x.has, path: x.path, ..One::default() };
            let from = |bits: u64, i: usize| bits & Flow::param(i).pii.params != 0;
            let given = args.iter().enumerate().filter(|(i, _)| from(x.params, *i)).map(|(_, a)| of(a));
            let inside = args.iter().enumerate().filter(|(i, _)| from(x.whole, *i)).map(|(_, a)| held(a));
            let under = (x.params & Flow::under().pii.params != 0).then(|| of(&under));
            given.chain(inside).chain(under).fold(start, One::join)
        };
        let pii = |x: One| one(x, |f| f.pii, |f| f.held.0);
        let secret = |x: One| one(x, |f| f.secret, |f| f.held.1);
        Flow { pii: pii(self.pii), secret: secret(self.secret), held: (pii(self.held.0), secret(self.held.1)) }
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
        let held = (one(self.held.0), one(self.held.1));
        Flow { pii: one(self.pii), secret: one(self.secret), held }
    }

    /// Whether it is made of the parameter at `i` itself, and whether of what is in that. `None` is the condition that the
    /// call stands under.
    pub(super) fn looks_at(self, i: Option<usize>) -> (bool, bool) {
        let bits = i.map_or(Flow::under(), Flow::param).pii.params;
        let any = |of: fn(One) -> u64| (of(self.pii) | of(self.secret)) & bits != 0;
        (any(|x| x.params), any(|x| x.whole))
    }

    /// How it got `label`.
    pub(super) fn path(self, label: LabelSet) -> Option<usize> {
        if label.secret { self.secret.path } else { self.pii.path }
    }
}

/// Whether two are alike but for how they came about.
impl PartialEq for Flow {
    fn eq(&self, other: &Flow) -> bool {
        let same = |a: One, b: One| (a.has, a.params, a.whole) == (b.has, b.params, b.whole);
        let held = same(self.held.0, other.held.0) && same(self.held.1, other.held.1);
        same(self.pii, other.pii) && same(self.secret, other.secret) && held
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
    fn a_body_that_looks_at_all_of_a_parameter_has_the_labels_of_what_is_in_it() {
        let person = Flow::NONE.holding(Flow::of(SECRET, 0));
        assert_eq!(Flow::param(0).called(&[person], Flow::NONE).set(), LabelSet::NONE, "it is handed on as it is");
        let shown = Flow::param(0).join(Flow::param(0).inside());
        assert_eq!(shown.called(&[person], Flow::NONE).set(), SECRET);
        // Through a body that knows no more of the type itself.
        assert_eq!(shown.called(&[Flow::param(0)], Flow::NONE).called(&[person], Flow::NONE).set(), SECRET);
    }

    #[test]
    fn parameters_beyond_the_last_bit_share_one() {
        let many: Vec<Flow> = (0..80).map(|i| if i == 79 { Flow::of(SECRET, 0) } else { Flow::NONE }).collect();
        assert_eq!(Flow::param(70).called(&many, Flow::NONE).set(), SECRET);
        assert_eq!(Flow::under().called(&many, Flow::NONE).set(), LabelSet::NONE);
    }
}
