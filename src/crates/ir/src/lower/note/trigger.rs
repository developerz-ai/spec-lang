//! What starts a call, and what holds when it runs late or twice: `@on`, `@retry`, `@idempotent`, `@within`.

use super::{NoteSpec, note_args};
use crate::error::IrError;
use crate::ids::ModuleId;
use crate::library::Trigger;
use crate::lower::Lowerer;
use crate::lower::cx::R;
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
            let (name, targs): (&str, &[ast::Arg]) = match &a.value.kind {
                AK::Call(c, targs) if c.as_name().is_some() => (c.as_name().unwrap_or_default(), targs),
                AK::Name(x) => (x, &[]),
                _ => ("", &[]),
            };
            let sig = self.library_note(m, name, a.span)?.filter(|s| s.allows.iter().any(|k| k == "on"));
            let Some(sig) = sig else {
                return Err(IrError::unsupported(
                    a.span,
                    format!("the trigger `{}`{}", self.prog.snippet(a.span), self.note_hint(name)),
                ));
            };
            out.push(self.note_use(&sig, targs, a.span)?);
        }
        Ok(out)
    }
}
