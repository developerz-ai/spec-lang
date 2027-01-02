//! `kind`: a word that declares. What it stands for is a template ([`crate::expand`]); here is what a table says of it.

use crate::expand::CORE_KINDS;
use crate::ids::*;
use crate::lower::Lowerer;
use crate::lower::cx::R;
use crate::lower::library::form;
use crate::program::*;
use spec_lang_syntax::ast;

impl Lowerer {
    pub(super) fn declare_kind(&mut self, info: DeclInfo) -> KindId {
        self.prog.kinds.push(KindSig { info, data: false, body: BodyRule::None });
        KindId(next_id(self.prog.kinds.len() - 1))
    }

    /// Its header has a form that a use can have: every kind is read when the uses are opened.
    pub(super) fn kind_signature(&mut self, k: KindId, m: ModuleId, decl: &ast::Decl) -> R<()> {
        if CORE_KINDS.contains(&decl.name.name.as_str()) {
            let what = format!("`{}` is a kind of the language", decl.name.name);
            return Err(form(decl.name.span, what).with_note("this one would never be read: give it another name"));
        }
        let body = match &decl.result {
            None => BodyRule::None,
            Some(_) if decl.generics.is_some() => BodyRule::Own,
            Some(r) => BodyRule::Of(self.lower_ty(m, &r.ty)?),
        };
        let sig = &mut self.prog.kinds[k.index()];
        (sig.data, sig.body) = (decl.params.is_some(), body);
        Ok(())
    }
}
