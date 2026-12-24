//! What data is, wherever it flows: `@pii`, `@secret`, and whose it is, `@tenant`.

use super::NoteSpec;
use super::args::{NoteScope, Takes, notes_named};
use crate::error::IrError;
use crate::ids::{DeclRef, FnId, ModuleId, TypeId, next_id};
use crate::lower::Lowerer;
use crate::lower::cx::{BodyKind, Cx, R};
use crate::lower::scope::Binding;
use crate::program::{Label, Tenant, TypeDef};
use spec_lang_syntax::Span;
use spec_lang_syntax::ast;

/// What holds a value.
const PLACES: &[&str] = &["type", "state", "field", "parameter"];

pub(super) const SPECS: &[NoteSpec] = &[
    NoteSpec { name: "pii", takes: Takes::Nothing, on: PLACES, means_on: PLACES, repeats: false },
    NoteSpec { name: "secret", takes: Takes::Nothing, on: PLACES, means_on: PLACES, repeats: false },
    NoteSpec {
        name: "tenant",
        takes: Takes::Args { first: Some("the field that says whose it is"), named: &["of"] },
        on: &["type"],
        means_on: &["type"],
        repeats: false,
    },
];

/// `@pii` and `@secret` among `notes`, in their order.
pub(super) fn labels(notes: &[ast::Note]) -> Vec<Label> {
    let one = |n: &ast::Note| match n.path.dotted().as_str() {
        "pii" => Some(Label::Pii),
        "secret" => Some(Label::Secret),
        _ => None,
    };
    notes.iter().filter_map(one).collect()
}

impl Lowerer {
    /// The labels on `p`, a `field` or a `parameter`. No other note means anything there.
    pub(crate) fn labels_on(&mut self, module: ModuleId, kind: &str, p: &ast::Param) -> R<Vec<Label>> {
        self.notes(NoteScope { module, decl: None, is_matched: false }, kind, &p.notes)?;
        Ok(labels(&p.notes))
    }

    /// `@tenant(owner)` or `@tenant(org, of: orgs_of)` on the type `t`, whose fields are known.
    pub(crate) fn tenant_of(&self, t: TypeId, m: ModuleId, decl: &ast::Decl) -> R<Option<Tenant>> {
        let Some(note) = notes_named(&decl.notes, "tenant").next() else { return Ok(None) };
        let wrong = |span: Span, what: String| IrError::error("E-NOTE-ARG", span, what);
        let TypeDef::Record(fields) = &self.prog.ty(t).def else {
            return Err(wrong(note.span, "a record says in a field whose it is, and this is none".into()));
        };
        let mut args = note.args.iter().flatten();
        let Some(first) = args.next() else { return Ok(None) };
        let named = first.value.as_name().and_then(|name| fields.iter().position(|f| f.name == name));
        let Some(field) = named else {
            let names: Vec<&str> = fields.iter().map(|f| f.name.as_str()).collect();
            let what = format!("`{}` is no field of `{}`", self.prog.snippet(first.value.span), decl.name.name);
            return Err(wrong(first.value.span, what).with_expected(names.join(", "), self.prog.snippet(first.span)));
        };
        let of = args.next().map(|a| self.whose_a_caller_has(m, &a.value)).transpose()?;
        Ok(Some(Tenant { field: next_id(field), of, span: note.span }))
    }

    fn whose_a_caller_has(&self, m: ModuleId, e: &ast::Expr) -> R<FnId> {
        let cx = Cx::new(m, BodyKind::Value);
        match self.binding_of(&cx, e) {
            Some(Ok(Binding::Decl(DeclRef::Fn(f)))) => Ok(f),
            Some(Err(e)) => Err(e),
            None if e.as_name().is_some() => Err(self.unknown_name(&cx, e.as_name().unwrap_or_default(), e.span)),
            _ => Err(IrError::error("E-NOTE-ARG", e.span, "this says of nobody what is theirs")
                .with_expected("the name of a `fn` that gives a set: `of: orgs_of`", self.prog.snippet(e.span))),
        }
    }
}
