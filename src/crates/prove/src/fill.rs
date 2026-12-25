//! An input for a branch: what the search left open there, as arguments and a world. What it does not say is drawn.

use crate::solve::Part;
use crate::sorts::Sorts;
use crate::term::Terms;
use spec_lang_ir::{LabelSet, NONE_TAG, SOME_TAG};
use spec_lang_lir::eval::value::Value;
use spec_lang_lir::eval::{Draw, Machine, draw};
use spec_lang_lir::{DTy, Field, LTy, TypeDef};
use spec_lang_proof::ConId;
use std::rc::Rc;

/// Fills in values of one start.
pub(crate) struct Filler<'f, 'd, 'l> {
    pub terms: &'f mut Terms,
    pub sorts: &'f mut Sorts<'l>,
    pub machine: &'f mut Machine<'l>,
    /// What is drawn where nothing is said.
    pub new: Draw<'d, 'l>,
}

impl<'l> Filler<'_, '_, 'l> {
    /// Puts what is said of a place into the value that was drawn for it, unless that makes it a value of another type.
    pub fn put(&mut self, to: &mut Value<'l>, part: Option<&Part>, ty: &'l LTy, check: &'l DTy) {
        if let Some(v) = part.and_then(|part| self.fill(part, ty, check, Some(to)))
            && matches!(self.machine.conform(&v, check, LabelSet::NONE), Ok(None))
        {
            *to = v;
        }
    }

    /// `drawn`: what stands there; `None` where nothing does yet.
    fn fill(&mut self, part: &Part, ty: &'l LTy, check: &'l DTy, drawn: Option<&Value<'l>>) -> Option<Value<'l>> {
        let check = self.bare(check);
        match (part, ty, check) {
            (_, LTy::Atomic(ty), DTy::Atomic(check)) => self.fill(part, ty, check, drawn),
            (Part::Bool(b), LTy::Bool, _) => Some(Value::Bool(*b)),
            (Part::Int(n), ..) => Value::Int(*n).dressed(ty),
            (Part::Lit(n), ..) => Value::Text(Rc::from(self.sorts.text_of(*n)?)).dressed(ty),
            (Part::Data(con, parts), ..) => self.data((*con, parts), ty, check, drawn),
            (Part::Map(keys), LTy::Map(kt, vt), DTy::Map(kc, vc)) => {
                let mut out = match drawn {
                    Some(Value::Map(m)) => (**m).clone(),
                    _ => Default::default(),
                };
                for (key, value) in keys {
                    let key = self.fill(key, kt, kc, None)?;
                    match value {
                        Some(value) => {
                            let old = out.get(&key).cloned();
                            let new = self.whole(value.as_ref(), vt, vc, old.as_ref())?;
                            out.insert(key, new);
                        }
                        None => _ = out.remove(&key),
                    }
                }
                Some(Value::Map(Rc::new(out)))
            }
            (Part::Map(keys), LTy::Set(t), DTy::Set(c)) => {
                let mut out = match drawn {
                    Some(Value::Set(s)) => (**s).clone(),
                    _ => Default::default(),
                };
                for (key, value) in keys {
                    let key = self.fill(key, t, c, None)?;
                    if value.is_some() {
                        out.insert(key)
                    } else {
                        out.remove(&key)
                    };
                }
                Some(Value::Set(Rc::new(out)))
            }
            (Part::Seq(members), LTy::List(t), DTy::List(c)) => {
                let mut out = match drawn {
                    Some(Value::List(xs)) => xs.iter().cloned().collect(),
                    _ => Vec::new(),
                };
                for x in members {
                    let x = self.fill(x, t, c, None)?;
                    if !out.contains(&x) {
                        out.push(x);
                    }
                }
                Some(Value::list(out))
            }
            _ => None,
        }
    }

    /// A record, a tuple, or one variant of several.
    fn data(
        &mut self,
        (con, parts): (ConId, &[Option<Part>]),
        ty: &'l LTy,
        check: &'l DTy,
        drawn: Option<&Value<'l>>,
    ) -> Option<Value<'l>> {
        let lir = self.sorts.lir;
        match (ty, check) {
            (LTy::Tuple(ts), DTy::Tuple(cs)) => {
                let old = if let Some(Value::Tuple(xs)) = drawn { &xs[..] } else { &[] };
                Some(Value::Tuple(Rc::new(self.each(parts, ts.iter().zip(cs), old)?)))
            }
            (LTy::Option(t), DTy::Option(c)) => {
                let tag = if self.sorts.con(self.terms, ty, SOME_TAG).ok()? == con { SOME_TAG } else { NONE_TAG };
                let of = if tag == SOME_TAG { vec![(&**t, &**c)] } else { Vec::new() };
                let old = self.old(drawn, tag);
                Some(Value::Variant(lir.option_type, tag, Rc::new(self.each(parts, of, &old)?)))
            }
            (LTy::Named(id), _) => match &lir.ty(*id).def {
                TypeDef::Record { fields } => {
                    let old = if let Some(Value::Record(_, xs)) = drawn { &xs[..] } else { &[] };
                    Some(Value::Record(*id, Rc::new(self.each(parts, typed(fields), old)?)))
                }
                TypeDef::Sum { variants } => {
                    let mut tags = (0..).zip(variants);
                    let (tag, variant) =
                        tags.find(|(tag, _)| self.sorts.con(self.terms, ty, *tag).is_ok_and(|c| c == con))?;
                    let old = self.old(drawn, tag);
                    Some(Value::Variant(*id, tag, Rc::new(self.each(parts, typed(&variant.fields), &old)?)))
                }
                TypeDef::Alias { .. } | TypeDef::RuleSet { .. } | TypeDef::Template => None,
            },
            _ => None,
        }
    }

    /// The fields that were drawn, where the same variant was.
    fn old(&self, drawn: Option<&Value<'l>>, tag: u32) -> Vec<Value<'l>> {
        match drawn {
            Some(Value::Variant(_, drawn, xs)) if *drawn == tag => xs.to_vec(),
            _ => Vec::new(),
        }
    }

    fn each(
        &mut self,
        parts: &[Option<Part>],
        of: impl IntoIterator<Item = (&'l LTy, &'l DTy)>,
        old: &[Value<'l>],
    ) -> Option<Vec<Value<'l>>> {
        let of = of.into_iter().enumerate();
        of.map(|(i, (t, c))| self.whole(parts.get(i).and_then(Option::as_ref), t, c, old.get(i))).collect()
    }

    fn whole(
        &mut self,
        part: Option<&Part>,
        ty: &'l LTy,
        check: &'l DTy,
        old: Option<&Value<'l>>,
    ) -> Option<Value<'l>> {
        match (part, old) {
            (Some(part), _) => self.fill(part, ty, check, old),
            (None, Some(old)) => Some(old.clone()),
            (None, None) => draw(self.machine, &mut self.new, &[], check).ok(),
        }
    }

    /// The type without its claims and names.
    fn bare(&self, mut t: &'l DTy) -> &'l DTy {
        loop {
            t = match t {
                DTy::Where(of, _) | DTy::Len { of, .. } => of,
                DTy::Named(id) => match &self.sorts.lir.ty(*id).def {
                    TypeDef::Alias { of } => of,
                    TypeDef::Record { .. } | TypeDef::Sum { .. } | TypeDef::RuleSet { .. } | TypeDef::Template => {
                        return t;
                    }
                },
                _ => return t,
            }
        }
    }
}

fn typed(fields: &[Field]) -> impl Iterator<Item = (&LTy, &DTy)> {
    fields.iter().map(|f| (&f.ty, &f.check))
}
