//! Patterns as closures.

use super::make::Maker;
use super::{Ran, Stop};
use crate::interp::Interp;
use crate::value::Value;
use spec_lang_ir::{Field, PatArg, Pattern, TypeDef};

/// Whether a value matches. The names of the pattern are locals then.
pub(super) type Matches = Box<dyn Fn(&mut Interp<'_>, &Value) -> Ran<bool>>;

impl<'p> Maker<'p> {
    /// `p`, where no steps are owed: it spends its own as it comes to them, for how far it goes hangs on the value.
    pub(super) fn pattern(&mut self, p: &'p Pattern) -> Matches {
        match p {
            Pattern::Wild => Box::new(|_, _| Ok(true)),
            Pattern::Bind(name, _) => {
                let slot = self.bind(*name);
                Box::new(move |it, v| {
                    it.set(slot, v.clone());
                    Ok(true)
                })
            }
            Pattern::Value(e) => {
                let x = self.apart(|m| m.get::<Value>(e));
                Box::new(move |it, v| Ok(x.run(it)? == *v))
            }
            Pattern::Variant { ty, tag, args, .. } => {
                let declared = match &self.prog.ty(*ty).def {
                    TypeDef::Sum(variants) => variants.get(*tag as usize).map_or(&[][..], |v| &v.fields),
                    _ => &[],
                };
                let (ty, tag, args) = (*ty, *tag, self.pattern_args(|n| place_in(declared, n), args));
                Box::new(move |it, v| match v {
                    Value::Variant(t, g, fields) if *t == ty && *g == tag => all_match(it, fields, &args),
                    _ => Ok(false),
                })
            }
            Pattern::Record { ty, args, .. } => {
                let declared = match &self.prog.ty(*ty).def {
                    TypeDef::Record(fields) => fields.as_slice(),
                    _ => &[],
                };
                let (ty, args) = (*ty, self.pattern_args(|n| place_in(declared, n), args));
                Box::new(move |it, v| match v {
                    Value::Record(t, fields) if *t == ty => all_match(it, fields, &args),
                    _ => Ok(false),
                })
            }
            Pattern::Tuple(ps, _) => {
                let ps: Vec<_> = ps.iter().enumerate().map(|(i, p)| (Some(i), self.pattern(p))).collect();
                Box::new(move |it, v| match v {
                    Value::Tuple(xs) if xs.len() == ps.len() => all_match(it, xs, &ps),
                    _ => Ok(false),
                })
            }
            Pattern::Range { lo, hi, inclusive, .. } => {
                let (Ok(lo), Ok(hi), inclusive) = (lo.whole(), hi.whole(), *inclusive) else {
                    let left = self.leaves();
                    return Box::new(move |it, _| left(it));
                };
                Box::new(move |_, v| match v {
                    Value::Int(n) => Ok(lo <= *n && if inclusive { *n <= hi } else { *n < hi }),
                    _ => Err(Stop::Trouble),
                })
            }
            Pattern::Failure { error, args, .. } => {
                let declared = match error.ty.map(|t| &self.prog.ty(t).def) {
                    Some(TypeDef::Record(fields)) => fields.as_slice(),
                    _ => &[],
                };
                let (name, args) = (error.name.clone(), self.pattern_args(|n| place_in(declared, n), args));
                Box::new(move |it, v| match v {
                    Value::Failure(f) if f.name == name => all_match(it, &f.data, &args),
                    _ => Ok(false),
                })
            }
            Pattern::Call { rule, args, .. } => {
                let params = &self.prog.rule(*rule).params;
                let named = |n: &str| params.iter().position(|p| p.name == *n);
                let (rule, args) = (*rule, self.pattern_args(named, args));
                Box::new(move |it, v| match v {
                    Value::Event(event) if event.rule() == Some(rule) => all_match(it, &event.args, &args),
                    _ => Ok(false),
                })
            }
        }
    }

    /// Positional patterns match fields in order; named ones by name.
    fn pattern_args(
        &mut self,
        named: impl Fn(&str) -> Option<usize>,
        args: &'p [PatArg],
    ) -> Vec<(Option<usize>, Matches)> {
        args.iter()
            .enumerate()
            .map(|(i, a)| {
                let at = match &a.name {
                    Some(name) => named(name),
                    None => Some(i),
                };
                (at, self.pattern(&a.pattern))
            })
            .collect()
    }
}

fn place_in(declared: &[Field], name: &str) -> Option<usize> {
    declared.iter().position(|f| f.name == *name)
}

fn all_match(it: &mut Interp<'_>, fields: &[Value], args: &[(Option<usize>, Matches)]) -> Ran<bool> {
    for (at, pattern) in args {
        let Some(x) = at.and_then(|i| fields.get(i)) else { return Ok(false) };
        if !pattern(it, x)? {
            return Ok(false);
        }
    }
    Ok(true)
}
