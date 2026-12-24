//! What starts a call, and what holds when it runs late or twice: `@on`, `@retry`, `@idempotent`, `@within`.

use super::NoteSpec;
use super::args::{NoteScope, Takes, clauses, dotted};
use crate::error::IrError;
use crate::expr::{Expr, ExprKind};
use crate::ids::{DeclRef, EventId, FnId, ModuleId, NoteId};
use crate::lower::Lowerer;
use crate::lower::cx::{BodyKind, Cx, R};
use crate::lower::scope::Binding;
use crate::names::NameTarget;
use crate::program::{Meaning, NoteUse, NoteValue, Timer, Trigger};
use spec_lang_syntax::ast::{self, ExprKind as AK};
use std::collections::BTreeSet;

pub(super) const SPECS: &[NoteSpec] = &[
    NoteSpec {
        name: "on",
        takes: Takes::one("a trigger"),
        on: &["rule", "task", "fn"],
        means_on: &["rule", "task", "fn"],
        repeats: true,
    },
    NoteSpec {
        name: "retry",
        takes: Takes::Args { first: Some("how often"), named: &["backoff", "on", "exhausted"] },
        on: &["rule", "task"],
        means_on: &["task"],
        repeats: true,
    },
    NoteSpec {
        name: "idempotent",
        takes: Takes::one("a key"),
        on: &["rule", "task"],
        means_on: &["rule", "task"],
        repeats: false,
    },
    NoteSpec {
        name: "within",
        takes: Takes::Args { first: Some("a time"), named: &["per", "over"] },
        on: &["fn", "rule", "task"],
        means_on: &["fn", "rule", "task"],
        repeats: false,
    },
];

/// What a trigger calls that does not say so itself.
const CALLED: &[&str] = &["rule", "task"];

impl Lowerer {
    /// `@idempotent(key)`: the key, over the parameters of the rule.
    pub(crate) fn idempotent_of(&mut self, cx: &mut Cx, decl: &ast::Decl) -> R<Option<Expr>> {
        let Some(key) = clauses(&decl.notes, "idempotent").next() else { return Ok(None) };
        self.lower_expr(cx, key).map(Some).map_err(|e| e.with_at("idempotent"))
    }

    /// Every `@on(trigger)` of `decl`: an event, or a trigger of the words its module may use.
    pub(crate) fn triggers_of(&mut self, m: ModuleId, decl: &ast::Decl) -> R<Vec<Trigger>> {
        let mut out = Vec::new();
        let mut seen = BTreeSet::new();
        for on in clauses(&decl.notes, "on") {
            if !seen.insert(self.prog.snippet(on.span).to_string()) {
                return Err(IrError::error("E-NOTE-DUP", on.span, "this trigger calls it already"));
            }
            let (word, args): (&ast::Expr, &[ast::Arg]) = match &on.kind {
                AK::Call(word, args) => (word, args),
                _ => (on, &[]),
            };
            let note = self.trigger_named(m, word)?;
            let event = match self.event_of(m, word) {
                // The module `http` has no `post`, and the handler of that name does.
                Err(_) if note.is_some() => None,
                found => found?,
            };
            if let Some(event) = event {
                let name = self.prog.snippet(word.span);
                if let Some(note) = note {
                    let library = self.prog.declared_by(&self.prog.note(note).info);
                    let what =
                        format!("`{name}` is an event and a trigger of the library `{library}`: rename the event");
                    return Err(IrError::error("E-NAME-AMBIG", word.span, what));
                }
                if matches!(on.kind, AK::Call(..)) {
                    let what = format!("an event is named alone: `@on({name})`");
                    return Err(IrError::error("E-NOTE-ARG", on.span, what).with_edit(on.span, name));
                }
                self.calls(decl, on, None)?;
                out.push(Trigger::Event { event, span: on.span });
                continue;
            }
            let Some(note) = note else {
                let hint = self.note_hint(&dotted(word).unwrap_or_default());
                let what = format!("no trigger `{}`{hint}", self.prog.snippet(word.span));
                return Err(IrError::error("E-NOTE-UNKNOWN", on.span, what));
            };
            self.calls(decl, on, Some(note))?;
            let next = match self.prog.note(note).meaning {
                Meaning::Data => None,
                Meaning::Timer(next) => Some(next),
                Meaning::Template | Meaning::Native(_) => {
                    let what = format!("`{}` starts nothing", self.prog.snippet(on.span));
                    return Err(IrError::error("E-NOTE-ARG", on.span, what));
                }
            };
            let word =
                self.note_use(NoteScope { module: m, decl: Some(decl), is_matched: true }, note, args, on.span)?;
            let timer = next.map(|next| timer_of(next, &word)).transpose()?;
            if timer.is_some() {
                nothing_to_give(decl, on)?;
            }
            out.push(Trigger::Word { word, timer });
        }
        Ok(out)
    }

    /// Whether the trigger, an event where there is no `note`, may call a declaration of this kind: a rule or a task,
    /// unless the note names others, `@allows(on, fn)`.
    fn calls(&self, decl: &ast::Decl, on: &ast::Expr, note: Option<NoteId>) -> R<()> {
        let named = note.into_iter().flat_map(|n| &self.prog.note(n).allows).map(String::as_str);
        let named: Vec<&str> = named.filter(|place| *place != "on").collect();
        let places = if named.is_empty() { CALLED } else { named.as_slice() };
        let kind = decl.kind.dotted();
        if places.contains(&kind.as_str()) {
            return Ok(());
        }
        let places = places.iter().map(|p| format!("a `{p}`")).collect::<Vec<_>>().join(" or ");
        let what = format!("`{}` calls {places}, and this is a `{kind}`", self.prog.snippet(on.span));
        let d = IrError::error("E-NOTE-PLACE", on.span, what).with_expected(places, format!("a `{kind}`"));
        Err(if kind == "fn" { d.with_note("a `fn` changes nothing, so it can only be asked") } else { d })
    }

    /// The event `word` names: one of this module, one bound by `use`, or `module.event`.
    fn event_of(&self, m: ModuleId, word: &ast::Expr) -> R<Option<EventId>> {
        match self.binding_of(&Cx::new(m, BodyKind::Value), word).transpose()? {
            Some(Binding::Decl(DeclRef::Event(e))) => Ok(Some(e)),
            _ => Ok(None),
        }
    }

    /// `cli`, or `http.post`: a trigger that a handler declares.
    fn trigger_named(&self, m: ModuleId, word: &ast::Expr) -> R<Option<NoteId>> {
        let found = match &word.kind {
            AK::Name(n) => self.word_note(m, n, word.span)?,
            AK::Field(h, name) => {
                let handler = h.as_name().map_or(Ok(None), |n| self.visible_handler(m, n, h.span))?;
                let own = handler.into_iter().flat_map(|h| &self.prog.handler(h).triggers);
                let full = dotted(word);
                let found = own.copied().find(|n| Some(&self.prog.note(*n).info.name) == full.as_ref());
                if let (Some(handler), Some(note)) = (handler, found) {
                    self.record(h.span, NameTarget::Decl(DeclRef::Handler(handler)));
                    self.record(name.span, NameTarget::Decl(DeclRef::Note(note)));
                }
                found
            }
            _ => None,
        };
        Ok(found.filter(|n| self.prog.note(*n).is_trigger()))
    }
}

/// `every(6h)`: its next time is `next(after, 6h)`.
fn timer_of(next: FnId, word: &NoteUse) -> R<Timer> {
    let arg = |v: &NoteValue| match v {
        NoteValue::Value(e) => Ok(e.clone()),
        NoteValue::Int(n) | NoteValue::Num { value: n, .. } => Ok(Expr::new(ExprKind::Int(*n), word.span)),
        _ => Err(IrError::error("E-NOTE-ARG", word.span, "a timer takes times and numbers")),
    };
    Ok(Timer { next, args: word.args.iter().map(|a| arg(&a.value)).collect::<R<_>>()? })
}

/// A rule that the time calls is called without arguments.
fn nothing_to_give(decl: &ast::Decl, on: &ast::Expr) -> R<()> {
    let Some(p) = decl.params.iter().flatten().find(|p| p.default.is_none()) else { return Ok(()) };
    let what = format!("the time gives nothing to `{}`: a parameter of what it calls needs a default", p.name.name);
    Err(IrError::error("E-NOTE-ARG", on.span, what))
}
