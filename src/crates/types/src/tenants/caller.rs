//! Who a declaration answers, and whose rows they may have.

use super::term::{Naming, Term};
use super::{Group, Pass};
use crate::ty::{Type, erase};
use spec_lang_diag::Diag;
use spec_lang_ir::{DeclRef, FnId, Guard, Param, Program, StateId, TypeDef, next_id};
use spec_lang_syntax::Span;
use std::rc::Rc;

/// The parameter that is the caller.
const CALLER: &str = "by";

#[derive(Clone, Debug)]
pub(super) enum Answers {
    /// Whatever calls it in the program, which answers for what it does with that.
    TheProgram,
    /// Somebody outside, and nothing says who: no row is theirs.
    Anybody,
    /// `by`, and whose rows they may have, by the group.
    By(Vec<Theirs>),
}

#[derive(Clone, Debug)]
pub(super) enum Theirs {
    /// `by`, or `users[by].org`.
    One(Term),
    /// `orgs_of(by)`.
    In(Term),
    /// Nothing says it, or several things do: what each would be.
    Unsaid(Vec<Term>),
}

impl Answers {
    pub(super) fn of(pass: &Pass<'_>, d: DeclRef) -> Answers {
        let p = pass.p;
        let (params, access): (&[Param], &[Guard]) = match d {
            DeclRef::Fn(f) => (&p.func(f).params, &p.func(f).access),
            DeclRef::Rule(r) => (&p.rule(r).params, &p.rule(r).access),
            _ => return Answers::TheProgram,
        };
        let Some(i) = params.iter().position(|x| x.name == CALLER) else {
            let is_open = !access.is_empty() || p.door(d).is_some();
            return if is_open { Answers::Anybody } else { Answers::TheProgram };
        };
        let by = (Term::Param(next_id(i)), erase(p, &params[i].ty, &[]));
        Answers::By((0..pass.groups.len()).map(|g| theirs(pass, g, &by)).collect())
    }

    pub(super) fn is_somebody(&self) -> bool {
        !matches!(self, Answers::TheProgram)
    }

    pub(super) fn theirs(&self, group: Group) -> Option<&Theirs> {
        if let Answers::By(theirs) = self { theirs.get(group) } else { None }
    }
}

/// What says whose rows each of `params` may have: that of the caller first, and last the field of a row itself, which says
/// whose that one is.
pub(super) fn naming(pass: &Pass<'_>, params: &[Param]) -> Naming {
    let (mut all, mut sets) = (Vec::new(), Vec::new());
    for (i, x) in params.iter().enumerate() {
        let one = (Term::Param(next_id(i)), erase(pass.p, &x.ty, &[]));
        for group in 0..pass.groups.len() {
            match theirs(pass, group, &one) {
                Theirs::One(t) => {
                    let is_of_a_row = matches!(&t, Term::Field(_, ty, n, _) if pass.of.get(ty) == Some(&(group, *n)));
                    all.push((x.name != CALLER, is_of_a_row, i, t));
                }
                Theirs::In(set) => sets.push((group, set)),
                Theirs::Unsaid(_) => {}
            }
        }
    }
    all.sort_by_key(|(is_no_caller, is_of_a_row, i, _)| (*is_no_caller, *is_of_a_row, *i));
    Naming { by_name: pass.by_name.clone(), theirs: all.into_iter().map(|(.., t)| t).collect(), sets }
}

/// Whose rows of `group` the caller `by` may have.
fn theirs(pass: &Pass<'_>, group: Group, (by, ty): &(Term, Type)) -> Theirs {
    let (p, of) = (pass.p, &pass.groups[group]);
    if let Some(f) = of.theirs {
        let takes = p.func(f).params.first().map(|x| erase(p, &x.ty, &[]));
        let is_asked = takes.as_ref() == Some(ty);
        return if is_asked { Theirs::In(Term::Call(f, 0, vec![by.clone()])) } else { Theirs::Unsaid(Vec::new()) };
    }
    if of.of == *ty {
        return Theirs::One(by.clone());
    }
    // The field of that type in the one row that a state has under the caller.
    let mut found = Vec::new();
    for (i, s) in p.states.iter().enumerate() {
        let Type::Map(key, row) = erase(p, &s.ty, &[]) else { continue };
        let Type::Named(row, args) = &*row else { continue };
        let TypeDef::Record(fields) = &p.ty(*row).def else { continue };
        if *key != *ty {
            continue;
        }
        for (n, f) in fields.iter().enumerate() {
            if erase(p, &f.ty, args) == of.of {
                let entry = Term::Row(StateId(next_id(i)), 0, Rc::new(by.clone()));
                found.push(Term::Field(Rc::new(entry), *row, next_id(n), 0));
            }
        }
    }
    match found.as_slice() {
        [one] => Theirs::One(one.clone()),
        _ => Theirs::Unsaid(found),
    }
}

/// `f` of `@tenant(org, of: f)` says of a caller whose rows they may have.
pub(super) fn gives_theirs(p: &Program, f: FnId, of: &Type, at: Span) -> Result<(), Box<Diag>> {
    let d = p.func(f);
    let gives = d.result.as_ref().map(|t| erase(p, t, &[]));
    let is_set = matches!(&gives, Some(Type::Set(item)) if **item == *of);
    if is_set && d.params.len() == 1 && d.generics.is_empty() {
        return Ok(());
    }
    let what = format!("`{}` does not say whose rows a caller may have", d.info.name);
    let wants = of.written().map_or_else(|| "the field".to_string(), |t| said(p, &t));
    Err(Box::new(
        Diag::error("E-NOTE-ARG", at, what)
            .with_expected(format!("fn {}(by: ..) -> Set[{wants}]", d.info.name), p.snippet(d.info.span)),
    ))
}

/// A type as source writes it.
pub(super) fn said(p: &Program, t: &spec_lang_ir::Ty) -> String {
    let text = spec_lang_ir::TyText { p, name: &|d| p.info(d).name.clone(), claim: &str::to_string };
    text.ty(t)
}
