//! `fn`.

use crate::expr::Callee;
use crate::ids::*;
use crate::lower::Lowerer;
use crate::lower::cx::{BodyKind, Cx, R};
use crate::native::{ExpandOp, Native};
use crate::program::*;
use crate::ty::Generic;
use spec_lang_syntax::ast::{self, Tail};

impl Lowerer {
    pub(super) fn declare_fn(&mut self, info: DeclInfo, generics: Vec<Generic>) -> DeclRef {
        self.prog.fns.push(FnDecl { generics, ..FnDecl::new(info) });
        DeclRef::Fn(FnId(next_id(self.prog.fns.len() - 1)))
    }

    pub(super) fn fn_signature(&mut self, f: FnId, m: ModuleId, decl: &ast::Decl) -> R<()> {
        let params = self.lower_params(m, decl)?;
        let result = self.lower_result(m, decl)?;
        let x = &mut self.prog.fns[f.index()];
        x.params = params;
        x.result = result;
        Ok(())
    }

    pub(super) fn fn_body(&mut self, f: FnId, m: ModuleId, decl: &ast::Decl) -> R<()> {
        let mut cx = self.params_cx(m, BodyKind::Fn, &decl.params, &self.prog.func(f).params);
        cx.traces(&self.prog.fns[f.index()].params);
        let notes = self.fn_notes(f, m, &mut cx, decl);
        self.or(notes, None, || ())?;
        let codec = self.owner.and_then(|t| Some((self.prog.layout_of(t)?.ty, codec_op(decl)?)));
        let body = match &decl.tail {
            _ if let Some((layout, op)) = codec => {
                let (body, fails) = self.codec(layout, op)?;
                self.prog.fns[f.index()].fails = fails;
                body
            }
            Tail::Body(ast::Body::Foreign { lang, symbol }) => self.foreign_body(m, lang, symbol)?,
            _ => self.written_body(&mut cx, decl)?,
        };
        let sig = self.sigs.get(&Callee::Fn(f)).cloned().unwrap_or_default();
        let cases = self.lower_cases(m, &sig, decl);
        let cases = self.or(cases, None, Vec::new)?;
        let x = &mut self.prog.fns[f.index()];
        x.body = body;
        x.cases = cases;
        Ok(())
    }

    fn fn_notes(&mut self, f: FnId, m: ModuleId, cx: &mut Cx, decl: &ast::Decl) -> R<()> {
        let access = self.access_of(cx, decl);
        let access = self.part(access)?;
        // A `fn` writes nothing, so an entry in its note is refused as an effect it cannot have.
        let uses = self.uses_of(m, cx, &decl.notes);
        let (uses, _) = self.part(uses)?;
        let (fails, triggers) = (self.errors_of(m, &decl.notes), self.triggers_of(m, decl));
        let (fails, triggers) = (self.part(fails)?, self.part(triggers)?);
        let (pre, post) = (self.pre_of(cx, &decl.notes), self.post_of(cx, &decl.notes));
        let (pre, post) = (self.part(pre)?, self.part(post)?);
        let (budget, memo) = (self.budget_of(m, decl), self.memo_of(m, decl));
        let (budget, memo) = (self.part(budget)?, self.part(memo)?);
        let x = &mut self.prog.fns[f.index()];
        x.access = access;
        x.pre = pre;
        x.post = post;
        x.uses = uses;
        x.fails = fails;
        x.triggers = triggers;
        x.budget = budget;
        x.memo = memo;
        Ok(())
    }
}

/// Which half of a layout's codec `decl` is: its body is that symbol, which the opening of the kind wrote.
fn codec_op(decl: &ast::Decl) -> Option<ExpandOp> {
    let Tail::Body(ast::Body::Foreign { lang, symbol }) = &decl.tail else { return None };
    match Native::find(&lang.name, &symbol.raw)? {
        Native::Expand(op @ (ExpandOp::Encode | ExpandOp::Decode)) => Some(op),
        _ => None,
    }
}
