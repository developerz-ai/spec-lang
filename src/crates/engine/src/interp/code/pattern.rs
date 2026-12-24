//! Patterns as closures. Those of failures and calls are left to the tree.

use super::make::Maker;
use super::{Ran, Stop};
use crate::interp::Interp;
use crate::value::Value;
use spec_lang_ir::{Field, PatArg, Pattern, TypeDef};

/// Whether a value matches. The names of the pattern are locals then.
pub(super) type Matches = Box<dyn Fn(&mut Interp<'_>, &Value) -> Ran<bool>>;

impl<'p> Maker<'p> {
    pub(super) fn has_patterns(&self, p: &Pattern) -> bool {
        match p {
            Pattern::Wild | Pattern::Bind(..) | Pattern::Value(_) => true,
            Pattern::Variant { args, .. } | Pattern::Record { args, .. } => {
                args.iter().all(|a| self.has_patterns(&a.pattern))
            }
            Pattern::Tuple(ps, _) => ps.iter().all(|p| self.has_patterns(p)),
            Pattern::Range { lo, hi, .. } => lo.whole().is_ok() && hi.whole().is_ok(),
            Pattern::Failure { .. } | Pattern::Call { .. } => false,
        }
    }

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
                let (ty, tag, args) = (*ty, *tag, self.pattern_args(declared, args));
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
                let (ty, args) = (*ty, self.pattern_args(declared, args));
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
                    return Box::new(|_, _| Err(Stop::Trouble));
                };
                Box::new(move |_, v| match v {
                    Value::Int(n) => Ok(lo <= *n && if inclusive { *n <= hi } else { *n < hi }),
                    _ => Err(Stop::Trouble),
                })
            }
            Pattern::Failure { .. } | Pattern::Call { .. } => Box::new(|_, _| Err(Stop::Trouble)),
        }
    }

    /// Positional patterns match fields in order; named ones by name.
    fn pattern_args(&mut self, declared: &[Field], args: &'p [PatArg]) -> Vec<(Option<usize>, Matches)> {
        args.iter()
            .enumerate()
            .map(|(i, a)| {
                let at = match &a.name {
                    Some(name) => declared.iter().position(|f| f.name == **name),
                    None => Some(i),
                };
                (at, self.pattern(&a.pattern))
            })
            .collect()
    }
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
