//! Which notes exist, where each may stand, and which this toolchain implements.
//! One row per note, in the file of the group that gives it meaning.
//! A library's notes come from its `vocab.slg` ([`crate::library`]).
//!
//! Card, Core notes: "closed set; one typed meaning; an unknown, misplaced or
//! contradictory note is an error".

mod app;
mod caller;
mod check;
mod contract;
mod label;
mod machine;
mod reason;
mod trigger;
mod vocabulary;

pub(crate) use reason::why_of;

use super::Lowerer;
use crate::error::IrError;
use crate::ids::ModuleId;
use spec_lang_syntax::ast;

/// A core note of the card.
struct NoteSpec {
    name: &'static str,
    /// The kinds the card lets it stand on; `*` is any.
    on: &'static [&'static str],
    /// The kinds of `on` where this toolchain gives it meaning. On the others it is `E-UNSUPPORTED`.
    means_on: &'static [&'static str],
    /// Whether one declaration may carry it more than once.
    repeats: bool,
}

const GROUPS: &[&[NoteSpec]] = &[
    reason::SPECS,
    contract::SPECS,
    check::SPECS,
    label::SPECS,
    caller::SPECS,
    trigger::SPECS,
    machine::SPECS,
    app::SPECS,
    vocabulary::SPECS,
];

/// The notes of the language that this toolchain gives a meaning, each with the kinds it has one on.
pub fn core_notes() -> impl Iterator<Item = (&'static str, &'static [&'static str])> {
    GROUPS.iter().copied().flatten().filter(|s| !s.means_on.is_empty()).map(|s| (s.name, s.means_on))
}

fn core_note(name: &str) -> Option<&'static NoteSpec> {
    GROUPS.iter().copied().flatten().find(|s| s.name == name)
}

impl Lowerer {
    /// Check every note of a declaration of `kind`. Errors only; the meaning is
    /// read by the declaration lowerer.
    pub(crate) fn check_notes(&mut self, m: ModuleId, kind: &str, notes: &[ast::Note]) -> Result<(), IrError> {
        let mut seen: Vec<String> = Vec::new();
        for n in notes {
            let name = n.path.dotted();
            let core = core_note(&name);
            let library = match core {
                Some(_) => None,
                None => self.library_note(m, &name, n.path.span)?,
            };
            let places: Vec<&str> = match (core, library) {
                (Some(spec), _) => spec.on.to_vec(),
                (None, Some(note)) => self.prog.note(note).allows.iter().map(String::as_str).collect(),
                (None, None) => {
                    return Err(IrError::error(
                        "E-NOTE-UNKNOWN",
                        n.span,
                        format!("no note `@{name}`{}", self.note_hint(&name)),
                    ));
                }
            };
            if !places.contains(&"*") && !places.contains(&kind) {
                return Err(IrError::error("E-NOTE-PLACE", n.span, format!("`@{name}` does not belong on a `{kind}`"))
                    .with_expected(places.join(", "), kind.to_string()));
            }
            let implemented = match core {
                Some(spec) => spec.means_on.contains(&kind),
                None => vocabulary::LIBRARY_KINDS.contains(&kind),
            };
            if !implemented {
                return Err(IrError::unsupported(n.span, format!("the note `@{name}` on a `{kind}`")));
            }
            let repeats = match (core, library) {
                (Some(spec), _) => spec.repeats,
                (None, note) => note.is_some_and(|n| self.prog.note(n).repeats),
            };
            if seen.contains(&name) && !repeats {
                return Err(IrError::error("E-NOTE-DUP", n.span, format!("`@{name}` appears twice")));
            }
            seen.push(name);
        }
        Ok(())
    }
}

/// The arguments of every note named `name`, in order.
pub(crate) fn note_args<'a>(
    notes: &'a [ast::Note],
    name: &str,
) -> impl Iterator<Item = (&'a ast::Note, &'a [ast::Arg])> {
    notes.iter().filter(move |n| n.path.dotted() == name).map(|n| (n, n.args.as_deref().unwrap_or(&[])))
}

#[cfg(test)]
mod tests {
    use super::GROUPS;
    use std::collections::BTreeSet;

    #[test]
    fn a_core_note_has_one_row_and_means_something_only_where_the_card_lets_it_stand() {
        let mut names = BTreeSet::new();
        for spec in GROUPS.iter().copied().flatten() {
            assert!(names.insert(spec.name), "`@{}` has two rows", spec.name);
            for kind in spec.means_on {
                assert!(spec.on.contains(&"*") || spec.on.contains(kind), "`@{}` on a `{kind}`", spec.name);
            }
        }
    }
}
