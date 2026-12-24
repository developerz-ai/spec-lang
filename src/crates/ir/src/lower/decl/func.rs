//! `fn`.

use crate::expr::Callee;
use crate::ids::*;
use crate::lower::Lowerer;
use crate::lower::cx::{BodyKind, R};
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
        let access = self.access_of(&mut cx, decl)?;
        // A `fn` writes nothing, so an entry in its note is refused as an effect it cannot have.
        let (uses, _) = self.uses_of(m, &mut cx, &decl.notes)?;
        let mut fails = self.errors_of(m, &decl.notes)?;
        let triggers = self.triggers_of(m, decl)?;
        let (pre, post) = (self.pre_of(&mut cx, &decl.notes)?, self.post_of(&mut cx, &decl.notes)?);
        let budget = self.budget_of(m, decl)?;
        let memo = self.memo_of(m, decl)?;
        let codec = self.owner.and_then(|t| Some((self.prog.layout_of(t)?.ty, codec_op(decl)?)));
        let body = match &decl.tail {
            _ if let Some((layout, op)) = codec => {
                let body;
                (body, fails) = self.codec(layout, op)?;
                body
            }
            Tail::Body(ast::Body::Foreign { lang, symbol }) => self.foreign_body(m, lang, symbol)?,
            _ => self.written_body(&mut cx, decl)?,
        };
        let sig = self.sigs.get(&Callee::Fn(f)).cloned().unwrap_or_default();
        let cases = self.lower_cases(m, &sig, decl)?;
        let x = &mut self.prog.fns[f.index()];
        x.access = access;
        x.pre = pre;
        x.body = body;
        x.post = post;
        x.cases = cases;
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
