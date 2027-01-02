//! Which notes exist, where each may stand, and which this toolchain implements.
//! One row per note, in the file of the group that gives it meaning.
//! Any other note is one a library or a module declares ([`crate::NoteSig`]).
//!
//! Card, Core notes: "closed set; one typed meaning; an unknown, misplaced or
//! contradictory note is an error".

mod app;
mod args;
mod caller;
mod check;
mod contract;
mod grant;
mod label;
mod machine;
mod reason;
mod trigger;
mod vocabulary;

/// Which parameter each argument of a note is for, as for those of a call.
pub(crate) use crate::lower::expr::call::{slots_of as slots, written};
pub(crate) use args::{NoteScope, clauses, dotted, notes_named, num_of};

use super::Lowerer;
use super::cx::R;
use crate::error::IrError;
use crate::expand::article;
use crate::ids::{DeclRef, ModuleId, NoteId};
use crate::lower::reserved::reserved;
use crate::native::{CheckOp, ExpandOp, Native};
use crate::program::{Assume, Meaning, NoteUse};
use args::{Takes, text_of};
use spec_lang_syntax::Span;
use spec_lang_syntax::ast;

/// The core notes of which some use is kept for a later version.
const RESERVED: [&str; 5] = ["assume", "place", "post", "pre", "retry"];

/// A core note of the card.
struct NoteSpec {
    name: &'static str,
    takes: Takes,
    /// The kinds the card lets it stand on; `*` is any.
    on: &'static [&'static str],
    /// The kinds of `on` where it has a meaning in 1.0. On the others it is kept for a later version, `E-RESERVED`.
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

/// The kinds a note of the language may stand on; `None` when `name` is none of them.
pub(crate) fn core_places(name: &str) -> Option<&'static [&'static str]> {
    core_note(name).map(|s| s.on)
}

/// Whether the language has a note `name` for one of `kinds`. On any other kind the name is free: a program may declare a
/// note of its own by it.
pub(crate) fn is_core_on(name: &str, kinds: &[&str]) -> bool {
    core_places(name).is_some_and(|on| on.contains(&"*") || kinds.iter().any(|kind| on.contains(kind)))
}

/// The notes of one declaration that say something about all of it. What the others mean, whoever lowers the
/// declaration reads by their name.
#[derive(Default)]
struct Notes {
    why: Option<(String, Span)>,
    assume: Option<(String, Span)>,
    /// Those of libraries and programs, but no trigger.
    words: Vec<NoteUse>,
}

impl Lowerer {
    /// The notes of `d`, a declaration of `kind`: each is one there is, stands where it may and has the arguments it
    /// takes. Gives `d` what they say of it.
    pub(crate) fn read_notes(&mut self, d: DeclRef, kind: &str, decl: &ast::Decl) -> R<()> {
        let module = self.decl_module(d);
        let Notes { why, assume, words } =
            self.notes(NoteScope { module, decl: Some(decl), is_matched: false }, kind, &decl.notes)?;
        if let DeclRef::App(a) = d {
            self.prog.apps[a.index()].notes = words;
        } else {
            self.prog.info_mut(d).words = words;
        }
        let info = self.prog.info_mut(d);
        (info.why, info.why_span) = why.unzip();
        info.assume = assume.map(|(reason, span)| Assume { reason, span });
        info.labels = label::labels(&decl.notes);
        Ok(())
    }

    /// The notes of a use of `kind` that the kind reads.
    pub(crate) fn notes_of_use(
        &mut self,
        module: ModuleId,
        kind: &str,
        decl: &ast::Decl,
        read: &[ast::Note],
    ) -> R<Vec<NoteUse>> {
        self.notes(NoteScope { module, decl: Some(decl), is_matched: false }, kind, read).map(|notes| notes.words)
    }

    /// The notes of what is no declaration of its own, an operation of a handler: none of a library.
    pub(crate) fn check_notes(&mut self, module: ModuleId, kind: &str, notes: &[ast::Note]) -> R<()> {
        self.notes(NoteScope { module, decl: None, is_matched: false }, kind, notes).map(|_| ())
    }

    /// `@requires(p, "..")`: `p` is over the parts of a use, and asked when one is opened.
    pub(crate) fn is_asked_of_uses(&self, note: NoteId) -> bool {
        matches!(self.prog.note(note).meaning, Meaning::Native(Native::Expand(ExpandOp::Requires)))
    }

    fn notes(&mut self, at: NoteScope<'_>, kind: &str, notes: &[ast::Note]) -> R<Notes> {
        let mut out = Notes { why: text_of(notes, "why")?, assume: text_of(notes, "assume")?, words: Vec::new() };
        let mut seen: Vec<String> = Vec::new();
        for n in notes {
            let name = n.path.dotted();
            let is_core = is_core_on(&name, &[kind]);
            let word = if is_core { None } else { self.word_note(at.module, &name, n.path.span)? };
            let core = core_note(&name).filter(|_| word.is_none());
            let (places, repeats): (Vec<&str>, bool) = match (core, word) {
                (Some(spec), _) => (spec.on.to_vec(), spec.repeats),
                (None, Some(note)) => {
                    let sig = self.prog.note(note);
                    (sig.allows.iter().map(String::as_str).collect(), sig.repeats)
                }
                (None, None) => {
                    let what = format!("no note `@{name}`{}", self.note_hint(&name));
                    let d = IrError::error("E-NOTE-UNKNOWN", n.span, what);
                    return Err(match self.nearest_note(at.module, &name) {
                        Some(best) => d.with_edit(n.path.span, &best).with_note(format!("did you mean `@{best}`?")),
                        None => d,
                    });
                }
            };
            let is_of_a_call = word.is_some_and(|n| self.twice_of(n).is_some());
            let kind = if is_of_a_call && kind == "parameter" { "param" } else { kind };
            if !places.contains(&"*") && !places.contains(&kind) {
                let what = format!("`@{name}` does not belong on {} `{kind}`", article(kind));
                let places = places.join(", ");
                let mut d = IrError::error("E-NOTE-PLACE", n.span, what).with_expected(places, kind.to_string());
                if let Some(instead) = instead(&name, kind) {
                    d = d.with_note(instead);
                }
                return Err(d.with_note(format!("on {} `{kind}` may stand {}", article(kind), may_stand_on(kind))));
            }
            if let Some(spec) = core {
                spec.takes.check(&name, n, &self.prog.sources)?;
            }
            let implemented = match (core, word) {
                (Some(spec), _) => spec.means_on.contains(&kind),
                (None, note) => note.is_some_and(|n| match self.prog.note(n).meaning {
                    Meaning::Data | Meaning::Template => true,
                    Meaning::Native(Native::Expand(ExpandOp::Repeats)) => kind == "note",
                    Meaning::Native(Native::Check(CheckOp::CallKey | CheckOp::CallAsks)) => kind == "param",
                    // Asked when a use is opened: a note without children is none.
                    Meaning::Native(Native::Expand(ExpandOp::Requires)) => {
                        at.decl.is_some_and(|d| matches!(d.tail, ast::Tail::Children(_)))
                    }
                    _ => false,
                }),
            };
            if !implemented && RESERVED.contains(&name.as_str()) {
                return Err(self.not_yet(n, &name, kind, notes));
            }
            if !implemented {
                return Err(IrError::unsupported(n.span, format!("the note `@{name}` on {} `{kind}`", article(kind))));
            }
            if seen.contains(&name) && !repeats {
                let d = IrError::error("E-NOTE-DUP", n.span, format!("`@{name}` appears twice"));
                return Err(match core.is_some_and(|spec| spec.takes.is_list()) {
                    true => d.with_note(format!("one `@{name}` takes all of them, with `,` between")),
                    false => d,
                });
            }
            seen.push(name);
            if let Some(note) = word.filter(|note| !self.is_asked_of_uses(*note)) {
                out.words.push(self.note_use(at, note, n.args.as_deref().unwrap_or(&[]), n.span)?);
            }
        }
        Ok(out)
    }
}

impl Lowerer {
    /// A core note on a kind where a later 1.x may give it a meaning, and what says the same today.
    fn not_yet(&self, n: &ast::Note, name: &str, kind: &str, notes: &[ast::Note]) -> IrError {
        let form = format!("`@{name}` on {} `{kind}`", article(kind));
        let now = match name {
            "place" => "a state is one place, and what runs elsewhere is a library's",
            "pre" => "a task refuses with `@guard(p else Error)`, and its caller hears of it",
            "post" => "a promise stands on the `fn` that works the result out, or in a law",
            "retry" => "a `task` is what runs again: it has a key and a journal",
            _ => "a reason is `@why`; what holds is a law, or a test",
        };
        let d = reserved(n.span, form, now);
        match (name, n.args.as_deref()) {
            ("pre", Some([one])) if one.name.is_none() => {
                d.with_edit(n.span, format!("@guard({} else Refused)", self.prog.snippet(one.value.span)))
            }
            ("assume", _) if notes.iter().all(|x| x.path.dotted() != "why") => d.with_edit(n.path.span, "why"),
            _ => d,
        }
    }
}

/// What says the same of a declaration of this kind.
fn instead(note: &str, kind: &str) -> Option<&'static str> {
    Some(match (note, kind) {
        ("cases", "rule") => "a rule changes the world, so its example is a `test` that calls it",
        ("guard", "fn") => {
            "a `fn` cannot refuse: a narrower type keeps the value out, `n: 1..=9`, or it gives an `Option`"
        }
        ("guard", "test" | "law") => "a test expects a refusal with `call() -> fail Name;`",
        ("given", "rule" | "fn") => "where a test begins is said on the test",
        ("alloc", "task") => "a task keeps a journal, which takes memory: say it of the `fn` and the rules it calls",
        _ => return None,
    })
}

fn may_stand_on(kind: &str) -> String {
    let own = core_notes().filter(|(_, on)| on.contains(&"*") || on.contains(&kind));
    own.map(|(name, _)| format!("`@{name}`")).collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
mod tests {
    use super::{GROUPS, RESERVED};
    use crate::CORE_KINDS;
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

    #[test]
    fn a_core_note_means_something_wherever_it_may_stand_or_is_kept_for_later() {
        for spec in GROUPS.iter().copied().flatten().filter(|spec| !RESERVED.contains(&spec.name)) {
            let anywhere = CORE_KINDS.iter().chain(&["operation", "layout"]);
            let on: Vec<&str> = if spec.on.contains(&"*") { anywhere.copied().collect() } else { spec.on.to_vec() };
            for kind in on {
                assert!(spec.means_on.contains(&kind), "`@{}` on a `{kind}`", spec.name);
            }
        }
    }
}
