//! What an error tells whoever is refused (`docs/decisions/022-an-error-says-its-sentence.md`): its data, which goes out as
//! it is and so has nothing secret in it, and its sentence, which has no label at all, for it is read in logs too.

use super::Pass;
use super::body::Walk;
use super::flow::Flow;
use super::place::Holds;
use spec_lang_diag::Diag;
use spec_lang_ir::visit::named_types;
use spec_lang_ir::{DeclRef, Field, FnId, LabelSet, TypeDef, TypeId};
use spec_lang_syntax::Span;
use std::collections::BTreeMap;

impl<'p> Pass<'p> {
    /// Every error, by what it is declared with and not by who raises it: one that a kind declares, or a type that
    /// something is refused with.
    pub(super) fn read_errors(&mut self) {
        let p = self.p;
        let mut errors: BTreeMap<TypeId, Option<FnId>> = self.raised.keys().map(|t| (*t, None)).collect();
        errors.extend((0..).zip(&p.fns).filter_map(|(i, _)| Some((p.error_told_by(FnId(i))?, Some(FnId(i))))));
        for (error, sentence) in errors {
            if p.is_core(&p.ty(error).info) {
                continue;
            }
            let secret = self.secret_of(error);
            let wrong = secret.or_else(|| self.told(error, sentence?));
            self.errors.extend(wrong);
            self.read_defaults(error);
        }
    }

    /// The default of a field stands in the data of whoever gives none, and nobody sees it where the error is raised.
    fn read_defaults(&mut self, error: TypeId) {
        let p = self.p;
        let TypeDef::Record(fields) = &p.ty(error).def else { return };
        for f in fields {
            let Some(default) = &f.default else { continue };
            let mut walk = Walk::new(self, None);
            let flow = walk.expr(default);
            // No field of an error may say that it is secret.
            let secret = walk.pass.settled(None, flow).set().secret;
            let place = Holds {
                name: format!("the field `{}` of the error `{}`", f.name, p.ty(error).info.name),
                says: p.labels_of(&f.labels, &f.ty),
                written: (!secret).then_some(f.span),
            };
            walk.goes(flow, default.span, &place);
        }
    }

    /// The first `@secret` in the data of an error: on a field, on its type, or anywhere in what that holds.
    fn secret_of(&mut self, error: TypeId) -> Option<Diag> {
        let p = self.p;
        let d = p.ty(error);
        // Of a `type` nothing where it is declared says that it is an error.
        let raised = self.raised.get(&error).map(|at| p.location(*at));
        let says = |at: Span, what: String| {
            let what = format!("{what}, and an error goes to whoever is refused");
            let out = Diag::error("E-LABEL-FLOW", at, what);
            let out = match &raised {
                Some(raised) => out.with_note(format!("`{}` is an error, for it is raised ({raised})", d.info.name)),
                None => out,
            };
            out.with_note("let it say what is wrong without the value: a field less, or one that only names it")
        };
        if LabelSet::of(&d.info.labels).secret {
            return Some(says(d.info.name_span, format!("the error `{}` is `@secret`", d.info.name)));
        }
        let TypeDef::Record(fields) = &d.def else { return None };
        let field = fields.iter().find(|f| self.held(f).secret)?;
        let own = p.labels_of(&field.labels, &field.ty).secret;
        let has = if own { "is `@secret`" } else { "holds a `@secret` value" };
        Some(says(field.span, format!("the field `{}` of the error `{}` {has}", field.name, d.info.name)))
    }

    /// The labels of all that is in a field, those of the fields of what it holds too.
    fn held(&mut self, f: &Field) -> LabelSet {
        let mut named = Vec::new();
        named_types(&f.ty, &mut named);
        let own = self.p.labels_of(&f.labels, &f.ty);
        named.into_iter().fold(own, |out, t| out.join(self.whole_type(t)))
    }

    /// The sentence of an error, by the labels that the data says, whatever a test gives it. It is asked with the fields of
    /// the error, so a kind whose sentence names one without its label hides nothing.
    fn told(&mut self, error: TypeId, sentence: FnId) -> Option<Diag> {
        let p = self.p;
        let d = p.func(sentence);
        let TypeDef::Record(fields) = &p.ty(error).def else { return None };
        let data = d.params.iter().zip(fields).map(|(x, f)| self.param(x).join(self.field(f)));
        let data: Vec<Flow> = data.collect();
        let flow = self.fns.get(sentence.index())?.result.called(&data, Flow::NONE);
        let set = flow.set();
        if set.is_empty() {
            return None;
        }
        let name = &p.info(DeclRef::Type(error)).name;
        let what = format!("a `{set}` value goes into the sentence of the error `{name}`, which is read in logs too");
        let at = d.body.expr().map_or(d.info.name_span, |e| e.span);
        let mut out = Diag::error("E-LABEL-FLOW", at, what);
        for (at, how) in self.steps.to(flow.path(set)) {
            out = out.with_note(format!("{how} ({})", p.location(at)));
        }
        Some(out.with_note("let it name what the value is of; who may see it finds it in the data of the error"))
    }
}
