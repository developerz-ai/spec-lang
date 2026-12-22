//! Patterns: each is of the type of the value it is held against, and gives its names the types inside.

use super::Body;
use super::call::built;
use super::say::Why;
use crate::ty::{Type, erase};
use spec_lang_diag::Diag;
use spec_lang_ir::{Callee, DeclRef, Expr, ExprKind, OK_TAG, PatArg, Pattern, RuleId, SOME_TAG, TypeId};
use spec_lang_syntax::Span;

impl<'p> Body<'_, 'p> {
    /// The value that the arms of a `match` are held against. When none of them is of its type, it is the value that
    /// is wrong: said once, not at each arm.
    #[inline(never)]
    pub(super) fn scrutinee(&mut self, e: &'p Expr, arms: impl Iterator<Item = &'p Pattern>) -> Type {
        let value = self.synth(e);
        let asked: Vec<Type> = arms.filter_map(|p| self.asks(p)).collect();
        let [first, _, ..] = asked.as_slice() else { return value };
        if value == Type::Never || asked.iter().any(|t| self.it.solver.could(&value, t)) {
            return value;
        }
        let d = Diag::error("E-TYPE-MISMATCH", e.span, "no arm is of the type of this value")
            .with_expected(self.text(first), self.text(&value));
        self.blame(e);
        self.wrong(d)
    }

    /// The type a pattern is of by its form alone; a name says none.
    fn asks(&mut self, p: &Pattern) -> Option<Type> {
        Some(match p {
            Pattern::Variant { ty, .. } if *ty == self.p.option_type => Type::option(self.fresh()),
            Pattern::Variant { ty, .. } if *ty != self.p.result_type => Type::Named(*ty, Vec::new()),
            Pattern::Tuple(items, _) => Type::Tuple(items.iter().map(|_| self.fresh()).collect()),
            Pattern::Value(x) => match &x.kind {
                ExprKind::Int(_) => Type::int(),
                ExprKind::Text(_) => Type::Text,
                ExprKind::Bool(_) => Type::Bool,
                _ => return None,
            },
            _ => return None,
        })
    }

    /// `pattern` against a value of type `value`. Its names are locals from here on.
    #[inline(never)]
    pub(super) fn pattern(&mut self, pattern: &'p Pattern, value: &Type) {
        match pattern {
            Pattern::Wild => {}
            Pattern::Bind(name) => {
                let t = self.held(value.clone());
                self.bind(name, t);
            }
            Pattern::Value(x) => {
                let t = self.held(value.clone());
                self.check(x, &t, Why::Pattern);
            }
            Pattern::Variant { ty, tag, args, span } => {
                let fields = self.variant(pattern, *ty, *tag, args, value, *span);
                self.pattern_args(args, &fields);
            }
            Pattern::Tuple(items, span) => {
                let types: Vec<Type> = items.iter().map(|_| self.fresh()).collect();
                let tuple = Type::Tuple(types.clone());
                if *value != Type::Never && !self.unify(value, &tuple) {
                    self.pattern_mismatch(pattern, *span, value, &tuple);
                }
                for (item, t) in items.iter().zip(&types) {
                    self.pattern(item, t);
                }
            }
            Pattern::Call { rule, args, span } => {
                let known = match self.known(value) {
                    Type::Event(rules) => rules.contains(rule),
                    Type::Never | Type::Error => true,
                    _ => false,
                };
                if !known {
                    self.pattern_mismatch(pattern, *span, value, &Type::Event(vec![*rule]));
                }
                let rule = self.p.rule(*rule);
                let fields: Vec<_> = rule.params.iter().map(|x| (x.name.as_str(), erase(self.p, &x.ty, &[]))).collect();
                self.pattern_args(args, &fields);
            }
            Pattern::Record { span, .. } | Pattern::Range { span, .. } => {
                self.unsupported(*span, pattern.form());
            }
        }
    }

    /// The fields of a variant, each of its type in `value`.
    fn variant(
        &mut self,
        pattern: &'p Pattern,
        ty: TypeId,
        tag: u32,
        args: &'p [PatArg],
        value: &Type,
        span: Span,
    ) -> Vec<(&'p str, Type)> {
        let p = self.p;
        if ty == p.option_type {
            let inside = self.fresh();
            let option = Type::option(inside.clone());
            if *value != Type::Never && !self.unify(value, &option) {
                self.pattern_mismatch(pattern, span, value, &option);
                return vec![("value", Type::Error)];
            }
            return if tag == SOME_TAG { vec![("value", inside)] } else { Vec::new() };
        }
        if ty == p.result_type {
            let reply = match self.known(value) {
                Type::Reply(rules) => Some(rules),
                Type::Never | Type::Error => None,
                _ => {
                    let mut d = self.not_of(span, value, &Type::Result(Box::new(Type::Error)), Why::Pattern);
                    d.found = Some("the reply of a step".into());
                    self.wrong(d);
                    None
                }
            };
            if tag != OK_TAG {
                return vec![("error", reply.map_or(Type::Error, |_| Type::Failure))];
            }
            // What nobody reads may be of any type, a different one for each rule.
            let read = args.iter().any(|a| !matches!(a.pattern, Pattern::Wild));
            let given = reply.filter(|_| read).map_or(Type::Error, |rules| self.reply(&rules, span));
            return vec![("value", given)];
        }
        let sum = Type::Named(ty, Vec::new());
        if *value != Type::Never && !self.unify(value, &sum) {
            self.pattern_mismatch(pattern, span, value, &sum);
        }
        let fields = built(p, Callee::Variant(ty, tag)).map_or(&[][..], |(_, fields)| fields);
        fields.iter().map(|f| (f.name.as_str(), erase(p, &f.ty, &[]))).collect()
    }

    /// What every one of `rules` gives when it is not refused.
    fn reply(&mut self, rules: &[RuleId], span: Span) -> Type {
        let mut first: Option<(RuleId, Type)> = None;
        for r in rules {
            let rule = self.p.rule(*r);
            let t = self.it.result(DeclRef::Rule(*r), rule.result.as_ref(), &[]);
            match &first {
                None => first = Some((*r, t)),
                Some((one, given)) => {
                    let given = given.clone();
                    if !self.unify(&given, &t) {
                        let (one, other) = (&self.p.rule(*one).info.name, &rule.info.name);
                        let text = format!("`{one}` and `{other}` give two types, so `Ok(..)` has none");
                        let d = Diag::error("E-TYPE-MISMATCH", span, text)
                            .with_expected(self.text(&given), self.text(&t))
                            .with_note("ask for the event first, in a `match` on `event`, or write `Ok(_)`");
                        return self.wrong(d);
                    }
                }
            }
        }
        first.map_or(Type::Error, |(_, t)| t)
    }

    /// By position, then by name. The names and the number of them were read with the program.
    fn pattern_args(&mut self, args: &'p [PatArg], fields: &[(&'p str, Type)]) {
        for (i, a) in args.iter().enumerate() {
            let field = match &a.name {
                Some(name) => fields.iter().find(|(field, _)| field == name),
                None => fields.get(i),
            };
            self.pattern(&a.pattern, field.map_or(&Type::Error, |(_, t)| t));
        }
    }
}
