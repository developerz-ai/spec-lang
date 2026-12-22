//! What starts a call, and what holds when it runs late or twice: `@on`, `@retry`, `@idempotent`, `@within`.

use super::{NoteSpec, note_args};
use crate::error::IrError;
use crate::ids::ModuleId;
use crate::lower::Lowerer;
use crate::lower::cx::R;
use crate::program::Trigger;
use spec_lang_syntax::ast::{self, ExprKind as AK};

pub(super) const SPECS: &[NoteSpec] = &[
    NoteSpec { name: "on", on: &["rule", "task"], means_on: &["rule"], repeats: false },
    NoteSpec { name: "retry", on: &["rule", "task"], means_on: &[], repeats: true },
    NoteSpec { name: "idempotent", on: &["rule", "task"], means_on: &[], repeats: false },
    NoteSpec { name: "within", on: &["fn", "rule", "task"], means_on: &[], repeats: false },
];

impl Lowerer {
    /// Every `@on(trigger)`: a trigger of one of the module's libraries.
    pub(crate) fn triggers_of(&self, m: ModuleId, decl: &ast::Decl) -> R<Vec<Trigger>> {
        let mut out = Vec::new();
        for (n, args) in note_args(&decl.notes, "on") {
            let [a] = args else {
                return Err(IrError::error("E-NOTE-ARG", n.span, "`@on` takes one trigger"));
            };
            let (word, targs): (&ast::Expr, &[ast::Arg]) = match &a.value.kind {
                AK::Call(c, targs) => (c, targs),
                _ => (&a.value, &[]),
            };
            let name = word.as_name().unwrap_or_default();
            let note = self.library_note(m, name, word.span)?.filter(|n| self.prog.note(*n).is_trigger());
            let Some(note) = note else {
                return Err(IrError::unsupported(
                    a.span,
                    format!("the trigger `{}`{}", self.prog.snippet(a.span), self.note_hint(name)),
                ));
            };
            out.push(Trigger::Word { word: self.note_use(note, targs, a.span)?, timer: None });
        }
        Ok(out)
    }
}
