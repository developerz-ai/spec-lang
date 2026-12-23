//! A type of texts that no text is: what its patterns and its size say is never true of one.

use spec_lang_diag::Diag;
use spec_lang_ir::visit::{claims_in, types_of};
use spec_lang_ir::{ClaimUse, Patterned, Program, Ty};

pub(crate) fn check_texts(p: &Program) -> Vec<Diag> {
    let mut claims = Vec::new();
    for d in p.own() {
        types_of(p, d).into_iter().for_each(|t| claims_in(t, &mut claims));
    }
    let none = claims.into_iter().filter_map(|id| {
        let claim = p.claim(id);
        let whole = Ty::Where(Box::new(claim.self_ty.clone()), ClaimUse { id, args: Vec::new() });
        let is_none = matches!(p.fitting(&whole), Some(Patterned::Nothing))
            // Said once, by the claim that rules out the last text.
            && !matches!(p.fitting(&claim.self_ty), Some(Patterned::Nothing));
        is_none.then(|| {
            Diag::error("E-CLAIM", claim.expr.span, "no text is one: what its patterns and its size say is never true")
        })
    });
    none.collect()
}
