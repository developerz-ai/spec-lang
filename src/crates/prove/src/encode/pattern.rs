//! Patterns: when one matches, and what it binds then.

use super::{Encoder, Flow, Local, R, Sv, law, lost};
use crate::term::Terms;
use spec_lang_ir::OK_TAG;
use spec_lang_lir::node::{Pat, PatStep, PathStep};
use spec_lang_lir::{LTy, TypeDef};
use spec_lang_proof::TermId;
use spec_lang_syntax::Span;
use std::rc::Rc;

/// What a pattern looks at.
#[derive(Clone, Debug)]
pub(crate) enum Of {
    Value(TermId, LTy),
    Event(Rc<law::Event>),
}

impl<'l> Encoder<'l> {
    /// What a pattern looks at when it looks at this, which has the type `ty` in the program.
    pub(super) fn looked_at(&mut self, v: &Sv<'l>, ty: &LTy) -> R<Of> {
        Ok(match v {
            Sv::Event(e) => Of::Event(e.clone()),
            // The reply of a step: of which rule is known here, and so its type.
            Sv::Reply(t, ty) => Of::Value(*t, (**ty).clone()),
            v => {
                let t = self.term(v)?;
                self.opens(t, ty)?;
                Of::Value(t, ty.clone())
            }
        })
    }

    /// When the value matches, and the locals bound where it does.
    pub(super) fn matches(&mut self, fl: &mut Flow<'l>, of: &Of, pat: &'l Pat) -> R<(TermId, Vec<Local<'l>>)> {
        let nowhere = Span { file: spec_lang_syntax::FileId(0), lo: 0, hi: 0 };
        let mut hit = Terms::TRUE;
        let mut bound = Vec::new();
        for step in &pat.steps {
            if hit == Terms::FALSE {
                return Ok((hit, Vec::new()));
            }
            let holds = match step {
                PatStep::Tag { path, ty: named, tag } => {
                    let (part, is, there) = self.part_of(of, path, nowhere)?;
                    // A value of a built-in sum has the type of its payload, not the one the pattern names.
                    let whole = match &is {
                        LTy::Option(_) | LTy::Outcome(_) => is,
                        _ => LTy::Named(*named),
                    };
                    self.opens(part, &whole)?;
                    let con = self.sorts.con(&mut self.terms, &whole, *tag)?;
                    let is = self.terms.is(con, part)?;
                    self.terms.and(&[there, is])?
                }
                PatStep::Error { path, name } => {
                    let (part, _, there) = self.part_of(of, path, nowhere)?;
                    let cons: Vec<_> = self.sorts.failures_named(name).into_iter().map(|(c, _)| c).collect();
                    let mut any = Vec::new();
                    for con in cons {
                        any.push(self.terms.is(con, part)?);
                    }
                    let is = self.terms.or(&any)?;
                    self.terms.and(&[there, is])?
                }
                PatStep::Equals { path, value } => {
                    let (part, _, there) = self.part_of(of, path, value.span)?;
                    let before = self.terms.and(&[hit, there])?;
                    let equal = self.choose(
                        fl,
                        (before, None),
                        |s, fl| {
                            fl.locals.extend(bound.iter().cloned());
                            let x = s.value(fl, value)?;
                            fl.locals.truncate(fl.locals.len() - bound.len());
                            match x {
                                Some(x) => Ok(Sv::T(s.terms.eq(part, x)?)),
                                None => Ok(Sv::Dead),
                            }
                        },
                        |_, _| Ok(Sv::T(Terms::FALSE)),
                    )?;
                    match equal {
                        Sv::Dead => return Ok((Terms::FALSE, Vec::new())),
                        v => self.term(&v)?,
                    }
                }
                PatStep::Event { path, rule } => match of {
                    Of::Event(e) if path.is_empty() => self.terms.truth(e.rule == *rule),
                    Of::Event(_) | Of::Value(..) => return lost(nowhere, "a call inside a value"),
                },
                PatStep::Within { lo, .. } => return lost(lo.span, "a pattern that is a range"),
                PatStep::Never => Terms::FALSE,
                PatStep::Bind { name, path, .. } => {
                    let (part, is, there) = self.part_of(of, path, nowhere)?;
                    self.opens(part, &is)?;
                    bound.push(Local { name: Rc::from(name.as_str()), value: Sv::T(part), check: None });
                    there
                }
            };
            hit = self.terms.and(&[hit, holds])?;
        }
        Ok((hit, bound))
    }

    /// The part of it a path leads to, its type, and when there is one.
    fn part_of(&mut self, of: &Of, path: &[PathStep], span: Span) -> R<(TermId, LTy, TermId)> {
        match (of, path) {
            (Of::Value(v, ty), path) => self.part(*v, ty, path, span),
            (Of::Event(e), [PathStep::EventArg { rule, index }, rest @ ..]) if e.rule == *rule => {
                let param = self.lir.rule(*rule).params.get(*index as usize);
                match param.zip(e.args.get(*index as usize)) {
                    Some((p, &arg)) => self.part(arg, &p.ty, rest, span),
                    None => lost(span, "an argument that is not there"),
                }
            }
            (Of::Event(_), _) => lost(span, "a part of a call"),
        }
    }

    /// The part a path leads to, its type, and when the value has it.
    pub(super) fn part(&mut self, v: TermId, ty: &LTy, path: &[PathStep], span: Span) -> R<(TermId, LTy, TermId)> {
        let mut at = (v, ty.clone());
        let mut there = Vec::new();
        for step in path {
            let (con, index, next, of_sum) = match step {
                PathStep::VariantField { ty: named, tag, index } => {
                    let (whole, next) = match &at.1 {
                        LTy::Option(x) => (at.1.clone(), Some((**x).clone())),
                        LTy::Outcome(x) if *tag == OK_TAG => (at.1.clone(), Some((**x).clone())),
                        LTy::Outcome(_) => (at.1.clone(), Some(LTy::Failure)),
                        _ => match &self.lir.ty(*named).def {
                            TypeDef::Sum { variants } => {
                                let field = variants.get(*tag as usize).and_then(|v| v.fields.get(*index as usize));
                                (LTy::Named(*named), field.map(|f| f.ty.clone()))
                            }
                            _ => (at.1.clone(), None),
                        },
                    };
                    let Some(next) = next else { return lost(span, "a part of a value that has none such") };
                    (self.sorts.con(&mut self.terms, &whole, *tag)?, *index, next, true)
                }
                PathStep::Field { ty: named, index } => {
                    let TypeDef::Record { fields } = &self.lir.ty(*named).def else {
                        return lost(span, "a field of no record");
                    };
                    let Some(f) = fields.get(*index as usize) else { return lost(span, "a field that is not there") };
                    (self.sorts.con(&mut self.terms, &LTy::Named(*named), 0)?, *index, f.ty.clone(), false)
                }
                PathStep::TupleItem(index) => {
                    let next = match &at.1 {
                        LTy::Tuple(ts) => ts.get(*index as usize).cloned(),
                        _ => None,
                    };
                    let Some(next) = next else { return lost(span, "an item of no tuple") };
                    (self.sorts.con(&mut self.terms, &at.1, 0)?, *index, next, false)
                }
                PathStep::EventArg { .. } => return lost(span, "an argument of a call"),
                PathStep::ErrorData(_) => return lost(span, "the data of an error"),
            };
            if of_sum {
                there.push(self.terms.is(con, at.0)?);
            }
            at = (self.terms.sel(con, index, at.0)?, next);
            self.opens(at.0, &at.1)?;
        }
        Ok((at.0, at.1, self.terms.and(&there)?))
    }
}
