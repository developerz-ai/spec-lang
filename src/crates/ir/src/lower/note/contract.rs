//! What a call needs, gives and touches: `@pre`, `@post`, `@guard`, `@fails`, `@uses`.

use super::{NoteSpec, note_args};
use crate::error::IrError;
use crate::ids::{DeclRef, ModuleId};
use crate::lower::Lowerer;
use crate::lower::cx::R;
use crate::lower::scope::Binding;
use crate::names::NameTarget;
use crate::program::Module;
use spec_lang_syntax::ast::{self, ExprKind as AK};

pub(super) const SPECS: &[NoteSpec] = &[
    NoteSpec { name: "pre", on: &["fn", "rule", "task"], means_on: &[], repeats: false },
    NoteSpec { name: "post", on: &["fn", "rule", "task"], means_on: &[], repeats: false },
    NoteSpec { name: "guard", on: &["rule", "task"], means_on: &["rule"], repeats: true },
    NoteSpec { name: "fails", on: &["fn", "rule", "task"], means_on: &[], repeats: false },
    NoteSpec { name: "uses", on: &["fn", "rule", "task"], means_on: &["fn", "rule"], repeats: false },
];

impl Lowerer {
    /// `@uses(...)` as written. A label of a library's handler (`screen.write`)
    /// needs a `use` of a library that offers the handler.
    pub(crate) fn uses_of(&self, m: ModuleId, decl: &ast::Decl) -> R<Vec<String>> {
        let mut uses = Vec::new();
        for (_, args) in note_args(&decl.notes, "uses") {
            for a in args {
                let label = self.prog.snippet(a.value.span).to_string();
                let subject = match &a.value.kind {
                    AK::Field(subject, _) => Some(&**subject),
                    _ => None,
                };
                if let Some(h) = self.prog.handlers.iter().find(|h| h.labels.contains(&label)) {
                    let Some(visible) = self.visible_handler(m, &h.info.name, a.span)? else {
                        let library = self.prog.declared_by(&h.info);
                        return Err(IrError::error(
                            "E-NAME-UNKNOWN",
                            a.span,
                            format!("`{label}` comes from the `{library}` library: add `use {library};`"),
                        ));
                    };
                    subject.into_iter().for_each(|s| self.record(s.span, NameTarget::Decl(DeclRef::Handler(visible))));
                } else {
                    subject.into_iter().for_each(|s| self.record_state(m, s));
                }
                uses.push(label);
            }
        }
        Ok(uses)
    }

    /// The state that a label of `m` names: `tasks`, or `board.tasks` for one of another module, called by the last
    /// part of its name whatever a `use` binds here. Two states with one label are named by neither word.
    fn record_state(&self, m: ModuleId, subject: &ast::Expr) {
        let (module, name, word) = match &subject.kind {
            AK::Name(n) => (None, n, subject.span),
            AK::Field(module, state) => (Some(&**module), &state.name, state.span),
            _ => return,
        };
        let meant = |x: &&Module| match module {
            None => x.id == m,
            Some(e) => x.id != m && e.as_name() == x.name.rsplit('.').next(),
        };
        let states = self.prog.modules.iter().filter(meant).filter_map(|x| match self.scopes.member(x.id, name) {
            Some(Binding::Decl(d @ DeclRef::State(_))) => Some((x.id, d)),
            _ => None,
        });
        if let [(owner, state)] = states.collect::<Vec<_>>()[..] {
            module.into_iter().for_each(|e| self.record(e.span, NameTarget::Module(owner)));
            self.record(word, NameTarget::Decl(state));
        }
    }
}
