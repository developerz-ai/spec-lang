//! What starts a call, and what holds when it runs late or twice: `@on`, `@retry`, `@idempotent`, `@within`.

use super::NoteSpec;
use super::args::{NoteScope, Takes, clauses, dotted};
use crate::error::IrError;
use crate::expr::{Expr, ExprKind};
use crate::ids::{DeclRef, EventId, FnId, ModuleId, NoteId, next_id};
use crate::lower::Lowerer;
use crate::lower::cx::{BodyKind, Cx, R};
use crate::lower::scope::Binding;
use crate::names::NameTarget;
use crate::native::{CheckOp, Native};
use crate::program::{Meaning, NoteUse, NoteValue, Timer, Trigger, Twice, TypeDef};
use crate::ty::Ty;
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
        self.placed(|e| e.with_at("idempotent"), |lw| lw.lower_expr(cx, key)).map(Some)
    }

    /// What `note` says of a call that is made twice, if it is one of those.
    pub(super) fn twice_of(&self, note: NoteId) -> Option<CheckOp> {
        match self.prog.note(note).meaning {
            Meaning::Native(Native::Check(op @ (CheckOp::CallKey | CheckOp::CallAsks))) => Some(op),
            _ => None,
        }
    }

    /// `@known_by("Idempotency-Key")` or `@only_asks(Get)` on the parameter `p`, a `ty`, by the words of `libs/vocab`.
    pub(crate) fn twice_on(&mut self, module: ModuleId, p: &ast::Param, ty: &Ty) -> R<Option<Twice>> {
        for n in &p.notes {
            let Some(note) = self.word_note(module, &n.path.dotted(), n.path.span)? else { continue };
            let Some(op) = self.twice_of(note) else { continue };
            let scope = NoteScope { module, decl: None, is_matched: false };
            let word = self.note_use(scope, note, n.args.as_deref().unwrap_or(&[]), n.span)?;
            let wrong = |what: String| IrError::error("E-NOTE-ARG", n.span, what);
            return match (op, word.args.first().map(|a| &a.value)) {
                (CheckOp::CallKey, Some(NoteValue::Text(name))) if !name.is_empty() => match ty {
                    Ty::Map(..) => Ok(Some(Twice::KnownBy(Some(name.clone())))),
                    _ => Err(wrong(format!("the entry \"{name}\" is one of a `Map`, and `{}` is none", p.name.name))),
                },
                (CheckOp::CallKey, _) => Ok(Some(Twice::KnownBy(None))),
                _ => {
                    let named = n.args.iter().flatten().next().map(|a| &a.value);
                    let tag = named.and_then(|e| self.variant_in(ty, e));
                    let text = |e: Option<&ast::Expr>| e.map_or("", |e| self.prog.snippet(e.span)).to_string();
                    let what = || format!("`{}` is no variant of `{}`", text(named), text(p.ty.as_ref()));
                    tag.map(|tag| Some(Twice::OnlyAsks(tag))).ok_or_else(|| wrong(what()))
                }
            };
        }
        Ok(None)
    }

    /// The variant of `ty` that `e` names.
    fn variant_in(&self, ty: &Ty, e: &ast::Expr) -> Option<u32> {
        let Ty::Named(sum, _) = ty else { return None };
        let TypeDef::Sum(variants) = &self.prog.ty(*sum).def else { return None };
        let tag = next_id(variants.iter().position(|v| e.as_name() == Some(v.name.as_str()))?);
        self.record(e.span, NameTarget::Variant(*sum, tag));
        Some(tag)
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
                // A name of core loses to one of the program; its trigger is no event, so what is written like one is it.
                let is_core = |note: &NoteId| self.prog.is_core(&self.prog.note(*note).info);
                if let Some(note) = note.filter(|n| !is_core(n) || matches!(on.kind, AK::Call(..))) {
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
