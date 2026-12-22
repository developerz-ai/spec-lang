//! What a call needs, gives and touches: `@pre`, `@post`, `@guard`, `@fails`, `@uses`.

use super::NoteSpec;
use super::args::{Takes, clauses};
use crate::error::IrError;
use crate::ids::{DeclRef, HandlerId, ModuleId};
use crate::lower::Lowerer;
use crate::lower::core::CORE;
use crate::lower::cx::R;
use crate::lower::scope::Binding;
use crate::names::NameTarget;
use crate::program::Module;
use spec_lang_syntax::ast::{self, ExprKind as AK};

pub(super) const SPECS: &[NoteSpec] = &[
    NoteSpec {
        name: "pre",
        takes: Takes::Clauses("condition"),
        on: &["fn", "rule", "task"],
        means_on: &[],
        repeats: false,
    },
    NoteSpec {
        name: "post",
        takes: Takes::Clauses("condition"),
        on: &["fn", "rule", "task"],
        means_on: &[],
        repeats: false,
    },
    NoteSpec {
        name: "guard",
        takes: Takes::Clauses("condition else Error"),
        on: &["rule", "task"],
        means_on: &["rule", "task"],
        repeats: true,
    },
    NoteSpec {
        name: "fails",
        takes: Takes::AnyClauses("Error"),
        on: &["fn", "rule", "task", "operation"],
        means_on: &["operation"],
        repeats: false,
    },
    NoteSpec {
        name: "uses",
        takes: Takes::AnyClauses("place.read"),
        on: &["fn", "rule", "task", "handler", "operation"],
        means_on: &["fn", "rule", "task", "handler", "operation"],
        repeats: false,
    },
];

impl Lowerer {
    /// `@uses(...)` as written. A label is an effect of a handler, which needs a `use` of a library or a module that
    /// offers the handler, or reads or writes a state, or emits an event.
    pub(crate) fn uses_of(&self, m: ModuleId, notes: &[ast::Note]) -> R<Vec<String>> {
        let mut uses = Vec::new();
        for e in clauses(notes, "uses") {
            let label = self.prog.snippet(e.span).to_string();
            let AK::Field(subject, verb) = &e.kind else {
                let what = format!("`{label}` is no effect: one is `place.read`, `place.write` or a handler's");
                return Err(IrError::error("E-NOTE-ARG", e.span, what));
            };
            let has = |h: &HandlerId| self.prog.handler(*h).labels.contains(&label);
            if let Some(h) = self.open_handlers().find(has) {
                let info = &self.prog.handler(h).info;
                let Some(visible) = self.visible_handler(m, &info.name, e.span)? else {
                    let from = self.use_of(info);
                    return Err(IrError::error("E-NAME-UNKNOWN", e.span, format!("`{label}` comes from {from}")));
                };
                self.record(subject.span, NameTarget::Decl(DeclRef::Handler(visible)));
            } else if !self.prog.module(CORE).words.handlers.iter().any(has) {
                self.place_label(m, subject, verb)?;
            }
            uses.push(label);
        }
        Ok(uses)
    }

    /// `tasks.write` of the module's own state, `board.tasks.read` of the state of another, `placed.emit` of an event. A
    /// module goes by its last name; where several have it, which one a label means is not known.
    fn place_label(&self, m: ModuleId, subject: &ast::Expr, verb: &ast::Ident) -> R<()> {
        let (module, name, word) = match &subject.kind {
            AK::Name(n) => (None, n, subject.span),
            AK::Field(module, state) => (Some(&**module), &state.name, state.span),
            _ => return Err(self.no_place(subject)),
        };
        let meant = |x: &&Module| match module {
            None => x.id == m,
            Some(e) => x.id != m && e.as_name() == x.name.rsplit('.').next(),
        };
        let named = self.prog.modules.iter().filter(meant).filter_map(|x| match self.scopes.member(x.id, name) {
            Some(Binding::Decl(d @ (DeclRef::State(_) | DeclRef::Event(_)))) => Some((x.id, d)),
            _ => None,
        });
        let named: Vec<(ModuleId, DeclRef)> = named.collect();
        if named.is_empty() {
            return Err(self.no_place(subject));
        }
        if let [(owner, decl)] = named[..] {
            module.into_iter().for_each(|e| self.record(e.span, NameTarget::Module(owner)));
            self.record(word, NameTarget::Decl(decl));
        }
        let does = |d: &DeclRef| match d {
            DeclRef::Event(_) => verb.name == "emit",
            _ => matches!(verb.name.as_str(), "read" | "write"),
        };
        if named.iter().any(|(_, d)| does(d)) {
            return Ok(());
        }
        let is_event = named.iter().all(|(_, d)| matches!(d, DeclRef::Event(_)));
        let (what, may) =
            if is_event { ("an event is emitted", "emit") } else { ("a state is read or written", "read or write") };
        let what = format!("{what}, not `{}`", verb.name);
        Err(IrError::error("E-NOTE-ARG", verb.span, what).with_expected(may, &verb.name))
    }

    /// Nothing that `subject` names has effects, or not the one that is asked for.
    fn no_place(&self, subject: &ast::Expr) -> IrError {
        let named = self.prog.snippet(subject.span);
        let handlers = self.open_handlers().chain(self.prog.module(CORE).words.handlers.iter().copied());
        let of = handlers.map(|h| self.prog.handler(h)).find(|h| h.info.name == named);
        match of {
            Some(h) => IrError::error("E-NOTE-ARG", subject.span, format!("handler `{named}` has no such effect"))
                .with_expected(h.labels.join(", "), self.prog.snippet(subject.span)),
            None => {
                let what = format!("no state and no handler `{named}` has an effect here");
                IrError::error("E-NAME-UNKNOWN", subject.span, what)
            }
        }
    }
}
