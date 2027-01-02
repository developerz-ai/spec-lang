//! `@memo(size: n)`: a cache that nobody can tell from none, but by the time a call takes.

use crate::effects::Effects;
use spec_lang_diag::Diag;
use spec_lang_ir::{FnDecl, Program};

/// `E-EFFECT-KIND` where what is kept could be another answer by now, `E-TYPE-MISMATCH` where nothing says whether a
/// call came before, and `E-NOTE-CLASH` beside `@alloc(none)`: what is kept takes memory.
pub(crate) fn check_memos(p: &Program, fns: &[Effects]) -> Vec<Diag> {
    p.fns.iter().zip(fns).flat_map(|(f, effects)| mistakes(p, f, effects)).collect()
}

fn mistakes(p: &Program, f: &FnDecl, effects: &Effects) -> Vec<Diag> {
    let Some(memo) = &f.memo else { return Vec::new() };
    let mut out = Vec::new();
    if let Some(alloc) = f.budget.no_alloc {
        let what = "`@memo` keeps results, and `@alloc(none)` takes no memory";
        out.push(Diag::error("E-NOTE-CLASH", memo.span, what).with_note(format!("it stands at {}", p.location(alloc))));
    }
    if let Some(read) = effects.labels(p, f.info.module).first() {
        let what = format!("`@memo` keeps what `{}` gave, and it has the effect `{read}`", f.info.name);
        let is_open = p.find_decl(&p.qualified(&f.info)).is_ok_and(|d| p.door(d).is_some());
        let note = if is_open {
            "the same arguments give the same, and whoever asks from outside says them: leave `@memo` out"
        } else {
            "the same arguments give the same: take what it reads as a parameter"
        };
        out.push(Diag::error("E-EFFECT-KIND", memo.span, what).with_note(note));
    }
    for x in f.params.iter().filter(|x| x.ty.holds_function()) {
        let what = "`@memo` finds a call by its arguments, and functions are not compared";
        out.push(Diag::error("E-TYPE-MISMATCH", x.span, what));
    }
    out.into_iter().map(|d| d.with_decl(p.qualified(&f.info))).collect()
}
