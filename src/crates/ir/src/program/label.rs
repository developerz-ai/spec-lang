//! Who may see a value (card, Labels): what is written on the place it is in, and on the types the place names.

use super::{Label, Program, TypeDef};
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

    #[must_use]
    pub fn without(self, other: LabelSet) -> LabelSet {
        LabelSet { pii: self.pii && !other.pii, secret: self.secret && !other.secret }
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
    /// The labels of all that is in a place which holds a `ty` and has these on it: theirs, and those of the types it
    /// names. A field's own are not among them, whoever reads the field meets them.
    pub fn labels_of(&self, on: &[Label], ty: &Ty) -> LabelSet {
        let named = self.named_in(ty);
        named.into_iter().fold(LabelSet::of(on), |out, t| out.join(LabelSet::of(&self.ty(t).info.labels)))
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
}
