//! Patterns: what each name in one is, and what a match hangs on.

use super::body::Walk;
use super::flow::{Flow, Val};
use spec_lang_ir::{PatArg, Pattern, TypeId};

impl<'p> Walk<'_, 'p> {
    /// Binds the names in `pattern`, held against `v`; and what a match hangs on beside it.
    pub(super) fn pattern(&mut self, pattern: &'p Pattern, v: &Val) -> Flow {
        let p = self.pass.p;
        match pattern {
            Pattern::Wild | Pattern::Range { .. } => Flow::default(),
            Pattern::Bind(name, _) => {
                self.bind(name, v.clone());
                Flow::default()
            }
            Pattern::Value(x) => self.expr(x).all(),
            Pattern::Tuple(items, _) => {
                let part = Val::of(v.all());
                items.iter().fold(Flow::default(), |out, x| out.join(self.pattern(x, &part)))
            }
            Pattern::Variant { ty, tag, args, .. } => {
                let is_some = *ty == p.option_type && *tag == 0;
                let part = if is_some { self.inside(v) } else { Val::of(v.all()) };
                args.iter().fold(Flow::default(), |out, a| out.join(self.pattern(&a.pattern, &part)))
            }
            Pattern::Record { ty, args, .. } => self.record(*ty, args, v),
            Pattern::Failure { args, .. } | Pattern::Call { args, .. } => {
                let part = Val::of(v.all());
                args.iter().fold(Flow::default(), |out, a| out.join(self.pattern(&a.pattern, &part)))
            }
        }
    }

    fn record(&mut self, ty: TypeId, args: &'p [PatArg], v: &Val) -> Flow {
        let names = self.fields_of(ty);
        let mut out = Flow::default();
        for (i, a) in (0..).zip(args) {
            let named = a.name.as_ref().and_then(|n| (0..).zip(&names).find(|(_, x)| x.as_str() == n).map(|(i, _)| i));
            let part = Val { term: self.field(v, ty, named.unwrap_or(i)), at: v.at, ..Val::of(v.all()) };
            out.add(self.pattern(&a.pattern, &part));
        }
        out
    }

    /// What is in `v`, an `Option` that is not `none`.
    pub(super) fn inside(&mut self, v: &Val) -> Val {
        v.there.iter().for_each(|f| self.stand.facts.learn(f));
        match &v.inside {
            Some(x) => (**x).clone().with(v.all()),
            None => Val::of(v.all()),
        }
    }
}
