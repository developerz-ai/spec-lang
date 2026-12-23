//! Patterns: what each name in one is bound to, and what it tells that one matched.

use super::body::Walk;
use super::flow::Flow;
use spec_lang_ir::{PatArg, Pattern, TypeDef};

impl<'p> Walk<'_, 'p> {
    /// Binds the names in `pattern`, held against a value with these labels; and what a match says of the value.
    pub(super) fn pattern(&mut self, pattern: &'p Pattern, value: Flow) -> Flow {
        let p = self.pass.p;
        match pattern {
            Pattern::Wild => Flow::NONE,
            Pattern::Bind(name, _) => {
                self.env.push((name, value));
                Flow::NONE
            }
            Pattern::Value(x) => value.join(self.expr(x)),
            Pattern::Range { .. } => value,
            Pattern::Tuple(items, _) => items.iter().fold(Flow::NONE, |out, item| out.join(self.pattern(item, value))),
            Pattern::Variant { ty, tag, args, .. } => {
                let names = match &p.ty(*ty).def {
                    TypeDef::Sum(variants) => variants.get(*tag as usize).map_or(&[][..], |v| &v.fields),
                    _ => &[],
                };
                let names = names.iter().map(|f| f.name.as_str()).collect();
                value.join(self.parts(args, names, |w, i| value.join(w.pass.field_of(*ty, Some(*tag), i))))
            }
            Pattern::Record { ty, args, .. } => {
                let names = match &p.ty(*ty).def {
                    TypeDef::Record(fields) => fields.iter().map(|f| f.name.as_str()).collect(),
                    _ => Vec::new(),
                };
                self.parts(args, names, |w, i| value.join(w.pass.field_of(*ty, None, i)))
            }
            Pattern::Failure { error, args, .. } => {
                let names = match error.ty.map(|t| &p.ty(t).def) {
                    Some(TypeDef::Record(fields)) => fields.iter().map(|f| f.name.as_str()).collect(),
                    _ => Vec::new(),
                };
                self.parts(args, names, |w, i| {
                    value.join(error.ty.map_or(Flow::NONE, |ty| w.pass.field_of(ty, None, i)))
                })
            }
            Pattern::Call { rule, args, .. } => {
                let names = p.rule(*rule).params.iter().map(|x| x.name.as_str()).collect();
                self.parts(args, names, |w, i| {
                    let known = w.pass.rules[rule.index()].params.get(i as usize).copied();
                    value.join(known.unwrap_or_default())
                })
            }
        }
    }

    /// The parts of a pattern, each against the part of the value it is for, by its name or its place.
    fn parts(&mut self, args: &'p [PatArg], names: Vec<&str>, part: impl Fn(&mut Self, u32) -> Flow) -> Flow {
        let mut out = Flow::NONE;
        for (i, a) in (0..).zip(args) {
            let named = a.name.as_ref().and_then(|n| (0..).zip(&names).find(|(_, name)| *name == n).map(|(i, _)| i));
            let flow = part(self, named.unwrap_or(i));
            out = out.join(self.pattern(&a.pattern, flow));
        }
        out
    }
}
