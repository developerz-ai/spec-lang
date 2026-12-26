//! What words a module may use, and what one of them means there: its own, those of the libraries and modules it `use`s.

use crate::error::IrError;
use crate::expr::Effect;
use crate::ids::*;
use crate::lower::Lowerer;
use crate::lower::core::CORE;
use crate::lower::cx::{BodyKind, Cx, OfRun, R};
use crate::lower::names::{Core, Named, nearest};
use crate::lower::note::core_notes;
use crate::lower::scope::{Binding, LookupError};
use crate::names::NameTarget;
use crate::native::EngineOp;
use crate::program::*;
use spec_lang_syntax::Span;
use spec_lang_syntax::ast::{self, ExprKind as AK};
use std::collections::BTreeSet;

/// What a law would ask of a test handler, a test can.
const OF_A_LAW: &str = "a law sees the states and the steps of a trace. A test with parameters asks it for many values: \
                        `test each_once(n: 1..=9, lost: 0..=4) = { net.drop(lost); .. }`";

impl Lowerer {
    /// `out.line` (called) or `out.text` (read): an operation of a handler, when `recv` is one. A handler of a library
    /// or of another module goes by its own name where nothing else has it. Tests read any handler's test operations;
    /// any other use needs a `use` of who offers the handler.
    pub(crate) fn effect_of(
        &self,
        cx: &Cx,
        recv: &ast::Expr,
        op: &ast::Ident,
        called: bool,
        span: Span,
    ) -> R<Option<Effect>> {
        let AK::Name(h) = &recv.kind else { return Ok(None) };
        let visible = match self.resolve(cx, h, recv.span) {
            Ok(Named::Bind(Binding::Decl(DeclRef::Handler(own)))) => Some(own),
            // `Id` is a type and a handler of core.
            Err(LookupError::Unknown) | Ok(Named::Core(Core::Id)) => {
                self.visible_handler(self.home(cx.module, recv.span), h, recv.span)?
            }
            // The module `mail` and the handler `mail` it declares: what one does not have is of the other.
            Ok(Named::Bind(Binding::Module(m))) => {
                let handler = self.visible_handler(self.home(cx.module, recv.span), h, recv.span)?;
                let has = |h: &HandlerId| self.prog.handler(*h).ops.iter().any(|o| o.name == op.name);
                let Some(handler) = handler.filter(has) else { return Ok(None) };
                if self.scopes.member(m, &op.name).is_some() {
                    let what = format!("`{h}.{}` is of the module `{h}` and of its handler", op.name);
                    return Err(IrError::error("E-NAME-AMBIG", span, what));
                }
                Some(handler)
            }
            _ => return Ok(None),
        };
        let found = match visible {
            Some(h) => Some(h),
            None => self.one_handler(h, recv.span, self.open_handlers())?,
        };
        let Some(hid) = found else { return Ok(None) };
        self.record(recv.span, NameTarget::Decl(DeclRef::Handler(hid)));
        let handler = self.prog.handler(hid);
        let written = format!("{h}.{}", op.name);
        let i = self.operation(hid, op).map_err(|e| e.with_span(span))?;
        let o = &handler.ops[i];
        if !self.core && o.native.is_some_and(|op| !op.is_performed()) {
            return Err(IrError::unsupported(span, format!("`{written}`")));
        }
        if o.params.is_some() != called {
            let msg =
                if called { format!("`{written}` is read, not called") } else { format!("write `{written}(...)`") };
            return Err(IrError::error("E-NAME-KIND", span, msg));
        }
        let is_asked = match o.native {
            Some(op) if op.is_of_a_run() => {
                cx.of_run == OfRun::All || cx.of_run == OfRun::Due && op == EngineOp::RunDue
            }
            _ => true,
        };
        let wrong = match o.kind {
            _ if !is_asked => {
                Some("a fact of a run: only the body of a task asks it, and `run.due` its `@idempotent` too")
            }
            OpKind::Rule if !matches!(cx.body, BodyKind::Rule | BodyKind::Task | BodyKind::Arm) => {
                Some("an effect: only a rule or a task sends it")
            }
            OpKind::Test if cx.body != BodyKind::Test => Some("a test handler: only tests read it"),
            OpKind::Task if cx.body != BodyKind::Task => Some("a call that waits for its reply: only a task makes it"),
            OpKind::Rule | OpKind::Fn | OpKind::Test | OpKind::Task => None,
        };
        if let Some(what) = wrong {
            let d = IrError::error("E-EFFECT-KIND", span, format!("`{written}` is {what}"));
            let is_asked_by_a_law = o.kind == OpKind::Test && cx.body == BodyKind::Law;
            return Err(if is_asked_by_a_law { d.with_note(OF_A_LAW) } else { d });
        }
        if o.kind != OpKind::Test && visible.is_none() {
            let what = format!("`{written}` comes from {}", self.use_of(&handler.info));
            let note = format!("the module has no `use {};`", self.prog.declared_by(&handler.info));
            return Err(IrError::error("E-NAME-UNKNOWN", span, what).with_note(note));
        }
        Ok(Some(Effect { handler: hid, op: next_id(i) }))
    }

    /// Which operation of `h` the word `op` names.
    pub(crate) fn operation(&self, h: HandlerId, op: &ast::Ident) -> R<usize> {
        let handler = self.prog.handler(h);
        let Some(i) = handler.ops.iter().position(|o| o.name == op.name) else {
            let what = format!("handler `{}` has no operation `{}`", handler.info.name, op.name);
            return Err(IrError::error("E-NAME-UNKNOWN", op.span, what));
        };
        self.record(op.span, NameTarget::Op(Effect { handler: h, op: next_id(i) }));
        Ok(i)
    }

    /// The modules whose words `m` may use: itself, the libraries and the modules it `use`s.
    pub(crate) fn word_modules(&self, m: ModuleId) -> BTreeSet<ModuleId> {
        let module = self.prog.module(m);
        let libraries = module.vocabularies.iter().filter_map(|v| self.prog.library(v)).map(|l| l.module);
        let used = module.uses.iter().filter_map(|u| match u {
            UseItem::Module { module, .. } => Some(*module),
            UseItem::Decl { .. } | UseItem::Vocabulary { .. } => None,
        });
        // The words of core lose to these: see `core_handler` and `word_note`.
        used.chain(libraries).filter(|used| *used != CORE).chain([m]).collect()
    }

    /// The kinds that `m` declares or may use.
    pub(crate) fn kinds_near(&self, m: ModuleId) -> impl Iterator<Item = KindId> {
        let all = self.word_modules(m).into_iter().flat_map(|m| self.prog.module(m).words.offered_kinds());
        // One that two libraries offer is one.
        all.collect::<BTreeSet<_>>().into_iter()
    }

    /// The libraries whose app shape an app of `m` may have.
    pub(crate) fn shapes_of(&self, m: ModuleId) -> Vec<AppShape> {
        self.word_modules(m).into_iter().filter_map(|m| self.prog.module(m).words.app.clone()).collect()
    }

    /// Where to get a word that a module may not use: "the `cli` library: add `use cli;`".
    pub(crate) fn use_of(&self, word: &DeclInfo) -> String {
        let from = self.prog.declared_by(word);
        let library = self.prog.module(word.module).library.is_some();
        let what = if library { format!("the `{from}` library") } else { format!("the module `{from}`") };
        format!("{what}: add `use {from};`")
    }

    /// The note or trigger that `name`, the word at `word`, is in `m`. Two of one name are `E-NOTE-AMBIG`.
    pub(crate) fn word_note(&self, m: ModuleId, name: &str, word: Span) -> R<Option<NoteId>> {
        let m = self.home(m, word);
        let called = |n: &NoteId| self.prog.note(*n).info.name == name;
        // `use cli.bin;` says which, as for any other name.
        let alone = self.prog.module(m).uses.iter().filter_map(|u| match u {
            UseItem::Decl { decl: DeclRef::Note(n), .. } => Some(*n),
            _ => None,
        });
        let mut found: Vec<NoteId> = alone.filter(called).collect();
        if found.is_empty() {
            let from = self.word_modules(m).into_iter();
            let all = from.flat_map(|m| self.prog.module(m).words.offered_notes()).filter(called);
            found = all.collect::<BTreeSet<_>>().into_iter().collect();
        }
        if found.is_empty() {
            found = self.prog.module(CORE).words.notes.iter().copied().filter(called).collect();
        }
        match found.as_slice() {
            [] => Ok(None),
            [one] => {
                self.record(word, NameTarget::Decl(DeclRef::Note(*one)));
                Ok(Some(*one))
            }
            many => {
                let from = many.iter().map(|n| format!("`{}`", self.prog.declared_by(&self.prog.note(*n).info)));
                let from = from.collect::<Vec<_>>().join(" and ");
                let what = format!("`{name}` is declared by {from}: use one of them in this module");
                Err(IrError::error("E-NOTE-AMBIG", word, what))
            }
        }
    }

    /// The note of the language, or of what `m` uses, whose name is nearest to `name`.
    pub(crate) fn nearest_note(&self, m: ModuleId, name: &str) -> Option<String> {
        let words = self.word_modules(m).into_iter().flat_map(|m| self.prog.module(m).words.notes.iter());
        let words = words.map(|n| self.prog.note(*n)).filter(|n| matches!(n.meaning, Meaning::Data));
        let words = words.map(|n| n.info.name.clone());
        let all: Vec<String> = core_notes().map(|(name, _)| name.to_string()).chain(words).collect();
        nearest(name, all.iter())
    }

    /// A hint for a note or trigger that no word of the module is: who does declare it.
    pub(crate) fn note_hint(&self, name: &str) -> String {
        let notes = self.prog.notes.iter().filter(|n| self.core || !self.prog.is_core(&n.info));
        let from: BTreeSet<String> = notes
            .filter(|n| n.info.name == name)
            .map(|n| format!("`use {};`", self.prog.declared_by(&n.info)))
            .collect();
        if from.is_empty() {
            return String::new();
        }
        format!(" (it comes from {})", from.into_iter().collect::<Vec<_>>().join(" or "))
    }

    /// The handler `name` that `m` may call.
    pub(crate) fn visible_handler(&self, m: ModuleId, name: &str, span: Span) -> R<Option<HandlerId>> {
        let one = |m: ModuleId| self.scopes.imported.get(m.index())?.get(name).copied();
        if let Some(Binding::Decl(DeclRef::Handler(h))) = one(m) {
            return Ok(Some(h));
        }
        let offered = self.word_modules(m).into_iter().flat_map(|m| self.prog.module(m).words.offered());
        Ok(self.one_handler(name, span, offered)?.or_else(|| self.core_handler(name)))
    }

    /// Core's own, which loses to one that the program or a library declares.
    fn core_handler(&self, name: &str) -> Option<HandlerId> {
        let mut core = self.prog.module(CORE).words.handlers.iter().copied();
        core.find(|h| self.prog.handler(*h).info.name == name)
    }

    /// Every handler but those of core, which no program may name yet.
    pub(crate) fn open_handlers(&self) -> impl Iterator<Item = HandlerId> {
        let all = (0..self.prog.handlers.len()).map(|i| HandlerId(next_id(i)));
        all.filter(|h| self.core || !self.prog.is_core(&self.prog.handler(*h).info))
    }

    /// The handler named `name` among `offered`. Two libraries may share one; two of one name are `E-NAME-AMBIG`.
    fn one_handler(&self, name: &str, span: Span, offered: impl Iterator<Item = HandlerId>) -> R<Option<HandlerId>> {
        let found: BTreeSet<HandlerId> = offered.filter(|h| self.prog.handler(*h).info.name == name).collect();
        if found.len() > 1 {
            let declarer = |h: &HandlerId| format!("`{}`", self.prog.declared_by(&self.prog.handler(*h).info));
            let from: Vec<String> = found.iter().map(declarer).collect();
            return Err(IrError::error(
                "E-NAME-AMBIG",
                span,
                format!("handler `{name}` is offered by {}: use one of them in this module", from.join(" and ")),
            ));
        }
        Ok(found.first().copied())
    }

    /// The pretend that `e` names in `m`: one of its own, or of a library or a module it `use`s.
    pub(crate) fn pretend_named(&self, m: ModuleId, e: &ast::Expr) -> R<Option<PretendId>> {
        if let Some(bound) = self.binding_of(&Cx::new(m, BodyKind::Value), e) {
            return Ok(match bound? {
                Binding::Decl(DeclRef::Pretend(h)) => Some(h),
                _ => None,
            });
        }
        let Some(name) = e.as_name() else { return Ok(None) };
        let words = self.word_modules(m).into_iter().flat_map(|m| self.prog.module(m).words.pretends.iter().copied());
        let found: Vec<PretendId> = words.filter(|h| self.prog.pretend(*h).info.name == name).collect();
        if found.len() > 1 {
            let from = found.iter().map(|h| format!("`{}`", self.prog.declared_by(&self.prog.pretend(*h).info)));
            let from = from.collect::<Vec<_>>().join(" and ");
            let what = format!("`{name}` is declared by {from}: use one of them in this module");
            return Err(IrError::error("E-NAME-AMBIG", e.span, what));
        }
        found.first().iter().for_each(|h| self.record(e.span, NameTarget::Decl(DeclRef::Pretend(**h))));
        Ok(found.first().copied())
    }
}
