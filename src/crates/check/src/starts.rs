//! A state begins with a value, which its declaration says or its type has: a collection is empty, an `Option` is `none`.
//! Read off the types, so that it is told with every other mistake of a declaration and not when a world is made.

use spec_lang_diag::{Diag, Edit};
use spec_lang_engine::display::show_ty;
use spec_lang_ir::shape::open;
use spec_lang_ir::{DeclRef, Program, StateDecl, Ty, TypeDef};
use spec_lang_syntax::Span;

pub(crate) fn check_starts(p: &Program) -> Vec<Diag> {
    let states = p.own().filter_map(|d| if let DeclRef::State(s) = d { Some(p.state(s)) } else { None });
    states.filter(|s| s.init.is_none() && !starts_empty(p, &s.ty)).map(|s| no_start(p, s)).collect()
}

fn starts_empty(p: &Program, ty: &Ty) -> bool {
    match &*open(p, ty).0 {
        Ty::Map(..) | Ty::Set(_) | Ty::List(_) | Ty::Option(_) => true,
        Ty::Len(t, ..) | Ty::Replicated(t, _) | Ty::Atomic(t) => starts_empty(p, t),
        _ => false,
    }
}

fn no_start(p: &Program, s: &StateDecl) -> Diag {
    let (name, ty) = (&s.info.name, show_ty(p, &s.ty));
    let what = format!("`{name}` needs a first value: only a collection and an `Option` begin without one");
    let d = Diag::error("E-TYPE-MISMATCH", s.info.name_span, what).with_decl(p.qualified(&s.info));
    let end = s.info.span.hi - u32::from(p.snippet(s.info.span).ends_with(';'));
    let there = first_of(p, s)
        .map(|first| Edit { span: Span { lo: end, hi: end, ..s.info.span }, text: format!(" = {first}") });
    let from_the_start = match there {
        Some(_) => "there is one from the start",
        None => "there is one from the start: it stands behind the type, `= ..`",
    };
    d.with_alternative(from_the_start, there.into_iter().collect())
        .with_alternative(format!("there is none until a rule writes it: `Option[{ty}]` begins as `none`"), Vec::new())
}

/// The plainest value of its type, where every value of the type will do.
fn first_of(p: &Program, s: &StateDecl) -> Option<String> {
    let (ty, claims) = open(p, &s.ty);
    if !claims.is_empty() {
        return None;
    }
    Some(match &*ty {
        Ty::Bool => "false".into(),
        Ty::Int | Ty::Word(_) => "0".into(),
        Ty::Text => "\"\"".into(),
        Ty::Range(r) if r.base == Ty::Int => {
            let (lo, hi) = r.whole().ok()?;
            let last = if r.inclusive { hi } else { hi.checked_sub(1)? };
            (lo <= last).then(|| 0.clamp(lo, last).to_string())?
        }
        Ty::Named(t, _) if p.ty(*t).info.module == s.info.module => match &p.ty(*t).def {
            TypeDef::Sum(variants) => variants.iter().find(|v| v.fields.is_empty())?.name.to_string(),
            _ => return None,
        },
        _ => return None,
    })
}
