//! The constants in the arguments of notes, and the defaults of words, are of their declared types, claims included.
//! What a note's form alone decides (`E-NOTE-ARG` for a missing argument, a text for a number) is told when it is read.

use crate::defaults::halt;
use spec_lang_diag::Diag;
use spec_lang_engine::Interp;
use spec_lang_engine::display::{show, show_ty};
use spec_lang_ir::{DeclRef, LabelSet, Program, TypedArg};
use spec_lang_types::Checked;

/// The code of every wrong argument of a note.
const WRONG: &str = "E-NOTE-ARG";

/// Each value a note is given or declares, in declaration order.
pub(crate) fn check_note_args(program: &Checked, it: &mut Interp<'_>) -> Vec<Diag> {
    let p = &program.prog;
    let mut out = Vec::new();
    let declared = p.notes.iter().flat_map(|sig| sig.typed_defaults().into_iter().map(|arg| (&sig.info, arg)));
    let given = p.own().flat_map(|d| given(p, d).into_iter().map(move |arg| (p.info(d), arg)));
    for (info, arg) in declared.chain(given) {
        let Some(ty) = arg.ty.filter(|_| arg.constant) else { continue };
        let e = arg.expr;
        let wrong = match it.eval_closed(e) {
            Ok(v) => match it.conform(&v, ty, LabelSet::NONE) {
                Ok(None) => None,
                Ok(Some(reason)) => {
                    let what = format!("`{}` does not fit `{}`: {reason}", p.snippet(e.span), arg.param.written);
                    Some(Diag::error(WRONG, e.span, what).with_expected(show_ty(p, ty), show(p, &v)))
                }
                Err(h) => halt(h, WRONG, Some(e.span)),
            },
            Err(h) => halt(h, WRONG, Some(e.span)),
        };
        out.extend(wrong.map(|d| d.with_decl(p.qualified(info))));
    }
    out
}

/// The values that the notes on `d` are given, those that its kind reads too.
pub(crate) fn given(p: &Program, d: DeclRef) -> Vec<TypedArg<'_>> {
    let words = p.note_uses(d).into_iter().chain(p.notes_read(d));
    let args = words.flat_map(|word| word.typed_given(p.note(word.note)));
    args.filter(|arg| arg.constant && arg.ty.is_some()).collect()
}
