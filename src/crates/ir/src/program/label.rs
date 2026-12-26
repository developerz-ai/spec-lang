//! Who may see a value (card, Labels): what is written on the place it is in, and on the types the place names.

use super::{Label, Param, Program, TypeDef};
use crate::ids::{ClaimId, TypeId};
use crate::ty::Ty;
use crate::visit::{claims_in, named_types};

/// Which of `@pii` and `@secret` a value has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LabelSet {
    pub pii: bool,
    pub secret: bool,
}

impl LabelSet {
    pub const NONE: LabelSet = LabelSet { pii: false, secret: false };
    /// Every set there is, each at the place its [`LabelSet::bits`] say.
    pub const ALL: [LabelSet; 4] = [
        LabelSet::NONE,
        LabelSet { pii: true, secret: false },
        LabelSet { pii: false, secret: true },
        LabelSet { pii: true, secret: true },
    ];

    pub fn of(labels: &[Label]) -> LabelSet {
        LabelSet {
            pii: labels.iter().any(|l| matches!(l, Label::Pii)),
            secret: labels.iter().any(|l| matches!(l, Label::Secret)),
        }
    }

    pub fn is_empty(self) -> bool {
        self == LabelSet::NONE
    }

    #[must_use]
    pub fn join(self, other: LabelSet) -> LabelSet {
        LabelSet { pii: self.pii || other.pii, secret: self.secret || other.secret }
    }

    /// What is in both.
    #[must_use]
    pub fn meet(self, other: LabelSet) -> LabelSet {
        LabelSet { pii: self.pii && other.pii, secret: self.secret && other.secret }
    }

    #[must_use]
    pub fn without(self, other: LabelSet) -> LabelSet {
        LabelSet { pii: self.pii && !other.pii, secret: self.secret && !other.secret }
    }

    /// Whether `other` has all of these.
    pub fn within(self, other: LabelSet) -> bool {
        self.without(other).is_empty()
    }

    /// As a number: `@pii` is 1, `@secret` 2.
    pub fn bits(self) -> u8 {
        u8::from(self.pii) | u8::from(self.secret) << 1
    }

    /// What stands where a value with these labels would: a hole of the stronger one's name, so that what holds it is
    /// source still and a test made of it asks for the value.
    pub fn hole(self) -> Option<&'static str> {
        if self.secret {
            Some("?secret")
        } else if self.pii {
            Some("?pii")
        } else {
            None
        }
    }
}

/// `@pii @secret`, as they are written.
impl std::fmt::Display for LabelSet {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let names = [(self.pii, "@pii"), (self.secret, "@secret")];
        let names: Vec<&str> = names.into_iter().filter(|(has, _)| *has).map(|(_, name)| name).collect();
        f.write_str(&names.join(" "))
    }
}

impl Program {
    /// Whether `@pii` or `@secret` stands anywhere.
    pub fn has_labels(&self) -> bool {
        let on = |labels: &[Label]| !LabelSet::of(labels).is_empty();
        let params = |ps: &[Param]| ps.iter().any(|x| on(&x.labels));
        self.types.iter().any(|t| {
            on(&t.info.labels)
                || match &t.def {
                    TypeDef::Record(fields) => fields.iter().any(|f| on(&f.labels)),
                    TypeDef::Sum(variants) => variants.iter().flat_map(|v| &v.fields).any(|f| on(&f.labels)),
                    TypeDef::Alias(_) | TypeDef::Rules(_) => false,
                }
        }) || self.states.iter().any(|s| on(&s.info.labels))
            || self.fns.iter().any(|f| params(&f.params))
            || self.rules.iter().any(|r| params(&r.params))
            || self.events.iter().any(|e| params(&e.params))
            || self.tests.iter().any(|t| params(&t.params))
            || self.laws.iter().any(|l| params(&l.params))
            || self.handlers.iter().flat_map(|h| &h.ops).any(|o| o.params.as_deref().is_some_and(params))
            || self.pretends.iter().any(|x| params(&x.config) || params(&x.state))
    }

    /// The labels of all that is in a place which holds a `ty` and has these on it: theirs, and those of the types it
    /// names. A field's own are not among them, whoever reads the field meets them.
    pub fn labels_of(&self, on: &[Label], ty: &Ty) -> LabelSet {
        let named = self.named_in(ty);
        named.into_iter().fold(LabelSet::of(on), |out, t| out.join(LabelSet::of(&self.ty(t).info.labels)))
    }

    /// The labels of what a parameter gets, as far as its declaration says: those written there, and those of its default.
    pub fn labels_of_param(&self, x: &Param) -> LabelSet {
        self.labels_of(&x.labels, &x.ty).join(x.by_default)
    }

    /// Every claim that a value of `ty` is held to, but for those of a record's fields.
    pub fn claims_of(&self, ty: &Ty) -> Vec<ClaimId> {
        let mut out = Vec::new();
        claims_in(ty, &mut out);
        for t in self.named_in(ty) {
            if let TypeDef::Alias(of) = &self.ty(t).def {
                claims_in(of, &mut out);
            }
        }
        out
    }

    /// The types `ty` names, and those that an alias among them stands for.
    fn named_in(&self, ty: &Ty) -> Vec<TypeId> {
        let (mut todo, mut seen) = (Vec::new(), Vec::new());
        named_types(ty, &mut todo);
        while let Some(t) = todo.pop() {
            if !seen.contains(&t) {
                seen.push(t);
                if let TypeDef::Alias(of) = &self.ty(t).def {
                    named_types(of, &mut todo);
                }
            }
        }
        seen
    }
}

#[cfg(test)]
mod tests {
    use super::LabelSet;

    #[test]
    fn the_stronger_label_names_the_hole() {
        let [pii, secret] = [LabelSet { pii: true, secret: false }, LabelSet { pii: false, secret: true }];
        assert_eq!(
            [LabelSet::NONE, pii, secret, pii.join(secret)].map(LabelSet::hole),
            [None, Some("?pii"), Some("?secret"), Some("?secret")]
        );
        assert_eq!(pii.join(secret).to_string(), "@pii @secret");
        assert_eq!(pii.join(secret).without(secret), pii);
    }

    #[test]
    fn a_set_stands_at_its_bits_and_is_within_those_that_have_its_labels() {
        for (i, set) in (0..).zip(LabelSet::ALL) {
            assert_eq!(set.bits(), i);
            for (j, other) in (0..).zip(LabelSet::ALL) {
                assert_eq!(set.within(other), i & j == i, "{set} in {other}");
            }
        }
    }
}
