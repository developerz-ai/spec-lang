//! What a module may use from its libraries.

use super::words::num_of;
use crate::error::IrError;
use crate::expr::Effect;
use crate::ids::*;
use crate::library::Library;
use crate::lower::Lowerer;
use crate::lower::core::CORE;
use crate::lower::cx::{BodyKind, Cx, R};
use crate::lower::scope::LookupError;
use crate::names::NameTarget;
use crate::program::*;
use spec_lang_syntax::Span;
use spec_lang_syntax::ast::{self, ExprKind as AK};
use std::collections::BTreeSet;

impl Lowerer {
    /// `out.line` (called) or `out.text` (read): an operation of a library's
    /// handler, when `recv` is a name nothing else binds. Tests read any
    /// loaded handler's test operations; any other use needs a `use` of a
    /// library that offers the handler.
    pub(crate) fn effect_of(
        &self,
        cx: &Cx,
        recv: &ast::Expr,
        op: &ast::Ident,
        called: bool,
        span: Span,
    ) -> R<Option<Effect>> {
        let AK::Name(h) = &recv.kind else { return Ok(None) };
        if !matches!(self.resolve(cx, h, recv.span), Err(LookupError::Unknown)) {
            return Ok(None);
        }
        let visible = self.visible_handler(cx.module, h, recv.span)?;
        let found = match visible {
            Some(h) => Some(h),
            None => self.loaded_handler(h, recv.span)?,
        };
        let Some(hid) = found else { return Ok(None) };
        self.record(recv.span, NameTarget::Decl(DeclRef::Handler(hid)));
        let handler = self.prog.handler(hid);
        let written = format!("{h}.{}", op.name);
        let Some(i) = handler.ops.iter().position(|o| o.name == op.name) else {
            return Err(IrError::error(
                "E-NAME-UNKNOWN",
                span,
                format!("handler `{h}` has no operation `{}`", op.name),
            ));
        };
        let effect = Effect { handler: hid, op: next_id(i) };
        self.record(op.span, NameTarget::Op(effect));
        let o = &handler.ops[i];
        if o.params.is_some() != called {
            let msg =
                if called { format!("`{written}` is read, not called") } else { format!("write `{written}(...)`") };
            return Err(IrError::error("E-NAME-KIND", span, msg));
        }
        match o.kind {
            OpKind::Rule if cx.body != BodyKind::Rule => {
                return Err(IrError::error(
                    "E-EFFECT-KIND",
                    span,
                    format!("`{written}` is an effect: only a rule sends it"),
                ));
            }
            OpKind::Test if cx.body != BodyKind::Test => {
                return Err(IrError::error(
                    "E-EFFECT-KIND",
                    span,
                    format!("`{written}` is a test handler: only tests read it"),
                ));
            }
            OpKind::Rule | OpKind::Fn | OpKind::Task | OpKind::Test => {}
        }
        if o.kind != OpKind::Test && visible.is_none() {
            let lib = self.prog.declared_by(&handler.info);
            return Err(IrError::error(
                "E-NAME-UNKNOWN",
                span,
                format!("`{written}` comes from the `{lib}` library: add `use {lib};`"),
            )
            .with_note(format!("the module has no `use {lib};`")));
        }
        Ok(Some(effect))
    }

    /// The libraries whose words the module may use: core its own.
    pub(crate) fn module_libraries(&self, m: ModuleId) -> Vec<&Library> {
        let used = self.prog.module(m).vocabularies.iter().filter_map(|v| self.prog.library(v));
        used.chain((m == CORE).then_some(&self.prog.core.library)).collect()
    }

    /// The note or trigger of the module's libraries that `name`, the word at `word`, is. Two libraries
    /// with one name is `E-NOTE-AMBIG`.
    pub(crate) fn library_note(&self, m: ModuleId, name: &str, word: Span) -> R<Option<NoteId>> {
        let libraries = self.module_libraries(m).into_iter();
        let found: Vec<NoteId> = libraries.filter_map(|l| self.prog.library_note(l, name)).collect();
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

    /// A hint for a note or trigger no used library declares: the loaded ones that do.
    pub(crate) fn note_hint(&self, name: &str) -> String {
        let libraries = self.prog.libraries.iter();
        let from: Vec<String> = libraries
            .filter(|l| self.prog.library_note(l, name).is_some())
            .map(|l| format!("`use {};`", l.name))
            .collect();
        if from.is_empty() { String::new() } else { format!(" (it comes from {})", from.join(" or ")) }
    }

    /// The handler `name` the module may call, from its libraries.
    pub(crate) fn visible_handler(&self, m: ModuleId, name: &str, span: Span) -> R<Option<HandlerId>> {
        self.one_handler(name, span, self.module_libraries(m).into_iter().flat_map(|l| self.prog.library_handlers(l)))
    }

    /// Any loaded handler named `name`.
    fn loaded_handler(&self, name: &str, span: Span) -> R<Option<HandlerId>> {
        self.one_handler(name, span, (0..self.prog.handlers.len()).map(|i| HandlerId(next_id(i))))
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

    /// Arguments of a library note checked against its signature, in parameter order.
    pub(crate) fn note_use(&self, note: NoteId, args: &[ast::Arg], span: Span) -> R<NoteUse> {
        let sig = self.prog.note(note);
        let form = || {
            IrError::error("E-NOTE-ARG", span, format!("`{}`", sig.form()))
                .with_expected(sig.form(), self.prog.snippet(span).to_string())
        };
        let args = bind_args(&sig.params.iter().map(|p| (p.name.clone(), p.ty.clone())).collect::<Vec<_>>(), args)
            .ok_or_else(form)?;
        let library = self.prog.declared_by(&sig.info).to_string();
        Ok(NoteUse { note, library, name: sig.info.name.clone(), args, span })
    }
}

/// Bind arguments to `(name, type)` parameters, positional then named; every
/// parameter is given once and each value has its type.
fn bind_args(params: &[(String, NoteTy)], args: &[ast::Arg]) -> Option<Vec<NoteArg>> {
    let mut slots: Vec<Option<NoteValue>> = vec![None; params.len()];
    for (i, a) in args.iter().enumerate() {
        let at = match &a.name {
            None => i,
            Some(n) => params.iter().position(|(p, _)| *p == n.name)?,
        };
        let (_, ty) = params.get(at)?;
        if slots[at].is_some() {
            return None;
        }
        slots[at] = Some(note_value(ty, &a.value)?);
    }
    params.iter().zip(slots).map(|((p, _), v)| v.map(|value| NoteArg { param: p.clone(), value })).collect()
}

fn note_value(ty: &NoteTy, e: &ast::Expr) -> Option<NoteValue> {
    match ty {
        NoteTy::Text => match &e.kind {
            AK::Text(t) if t.prefix.is_none() => Some(NoteValue::Text(t.raw.clone())),
            _ => None,
        },
        NoteTy::Int => match num_of(e)? {
            (v, None) => Some(NoteValue::Int(v)),
            _ => None,
        },
        NoteTy::Range { lo, hi, unit } => {
            let (v, u) = num_of(e)?;
            if u != *unit || v < *lo || v > *hi {
                return None;
            }
            Some(match u {
                Some(unit) => NoteValue::Num { value: v, unit },
                None => NoteValue::Int(v),
            })
        }
        NoteTy::Choice { variants, .. } => {
            let (name, args): (&str, &[ast::Arg]) = match &e.kind {
                AK::Name(n) => (n, &[]),
                AK::Call(c, args) => (c.as_name()?, args),
                _ => return None,
            };
            let v = variants.iter().find(|v| v.name == name)?;
            if v.params.is_empty() && matches!(e.kind, AK::Call(..)) {
                return None;
            }
            Some(NoteValue::Variant { name: name.to_string(), args: bind_args(&v.params, args)? })
        }
        // `note_ty` gives no parameter one of these.
        NoteTy::Bool | NoteTy::Name | NoteTy::Value(_) | NoteTy::Expr(_) | NoteTy::List(_) => None,
    }
}
