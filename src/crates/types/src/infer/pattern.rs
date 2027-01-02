//! Patterns: each is of the type of the value it is held against, and gives its names the types inside.

use super::Body;
use super::call::built;
use super::say::Why;
use crate::text::written;
use crate::ty::{Type, erase};
use spec_lang_diag::Diag;
use spec_lang_ir::num::{Num, Suffix};
use spec_lang_ir::{
    Callee, DeclRef, ErrorRef, Expr, ExprKind, Field, OK_TAG, PatArg, Pattern, RuleId, SOME_TAG, TypeDef, TypeId,
    nearest,
};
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
    fn asks(&mut self, p: &'p Pattern) -> Option<Type> {
        Some(match p {
            Pattern::Variant { ty, .. } if *ty == self.p.option_type => Type::option(self.fresh()),
            Pattern::Variant { ty, .. } if *ty != self.p.result_type => self.any_of(*ty),
            Pattern::Record { ty, .. } => self.any_of(*ty),
            Pattern::Range { .. } => Type::int(),
            Pattern::Tuple(items, _) => Type::Tuple(items.iter().map(|_| self.fresh()).collect()),
            Pattern::Value(x) => match &x.kind {
                ExprKind::Int(_) => Type::int(),
                ExprKind::Num(n) => return self.literal(n, x.span),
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
            Pattern::Bind(name, span) => {
                self.small_variant(name, *span, value);
                let t = self.held(value.clone());
                self.bind(name, t);
            }
            Pattern::Value(x) => {
                let t = self.held(value.clone());
                self.check(x, &t, Why::Pattern);
            }
            Pattern::Variant { ty, tag, args, span } => {
                let mut fields = self.variant(pattern, *ty, *tag, args, value, *span);
                if self.known(value) == Type::Error {
                    // Nor does anybody know what is in it.
                    let mut is_open = |t: &Type| self.known(t).any(&|t| matches!(t, Type::Var(_)));
                    fields.iter_mut().filter(|(_, t)| is_open(t)).for_each(|(_, t)| *t = Type::Error);
                }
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
            Pattern::Failure { error, args, span } => self.error(pattern, error, args, value, *span),
            Pattern::Record { ty, args, span } => {
                let record = self.any_of(*ty);
                if *value != Type::Never && !self.unify(value, &record) {
                    self.pattern_mismatch(pattern, *span, value, &record);
                }
                let fields = built(self.p, Callee::Record(*ty)).map_or(&[][..], |(_, fields)| fields);
                self.pattern_args(args, &self.typed_fields(fields, &record));
            }
            Pattern::Range { lo, hi, span, .. } => {
                let whole = |n: &Num| n.suffix == Suffix::None && n.whole().is_ok();
                if !(whole(lo) && whole(hi)) {
                    let what = "a range in a pattern is one of whole numbers";
                    self.wrong(Diag::error("E-TYPE-MISMATCH", *span, what).with_note(
                        "take the value by a name, and compare: `x => if lo <= x and x <= hi then .. else ..;`",
                    ));
                } else if *value != Type::Never && !self.unify(value, &Type::int()) {
                    self.pattern_mismatch(pattern, *span, value, &Type::int());
                }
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
                Type::Result(given) => {
                    return if tag == OK_TAG { vec![("value", *given)] } else { self.caught(args, span) };
                }
                Type::Never | Type::Error => None,
                _ => {
                    let mut d = self.not_of(span, value, &Type::Result(Box::new(Type::Error)), Why::Pattern);
                    d.found = Some("what `try_call` gives, or the reply of a step".into());
                    self.wrong(d);
                    None
                }
            };
            if tag != OK_TAG {
                return if reply.is_some() { self.caught(args, span) } else { vec![("error", Type::Error)] };
            }
            // What nobody reads may be of any type, a different one for each rule.
            let read = args.iter().any(|a| !matches!(a.pattern, Pattern::Wild));
            let given = reply.filter(|_| read).map_or(Type::Error, |rules| self.reply(&rules, span));
            return vec![("value", given)];
        }
        let sum = self.any_of(ty);
        if *value != Type::Never && !self.unify(value, &sum) {
            self.pattern_mismatch(pattern, span, value, &sum);
        }
        let fields = built(p, Callee::Variant(ty, tag)).map_or(&[][..], |(_, fields)| fields);
        self.typed_fields(fields, &sum)
    }

    /// Fields that the declaration of `of` writes, each of its type there.
    fn typed_fields(&self, fields: &'p [Field], of: &Type) -> Vec<(&'p str, Type)> {
        let own = if let Type::Named(_, own) = of { own.as_slice() } else { &[] };
        fields.iter().map(|f| (f.name.as_str(), erase(self.p, &f.ty, own))).collect()
    }

    /// A new name for a value whose variants are words in small letters may be one of them misspelt.
    fn small_variant(&mut self, name: &str, span: Span, value: &Type) {
        let Type::Named(ty, _) = self.known(value) else { return };
        let TypeDef::Sum(variants) = &self.p.ty(ty).def else { return };
        if variants.iter().any(|v| v.name.starts_with(char::is_uppercase)) {
            return;
        }
        let names: Vec<String> = variants.iter().map(|v| v.name.clone()).collect();
        let d = Diag::error("E-NAME-UNKNOWN", span, format!("no variant `{name}` of `{}`", self.p.ty(ty).info.name))
            .with_expected(names.join(", "), name);
        self.wrong(match nearest(name, names.iter()) {
            Some(v) => d.with_edit(span, v.clone()).with_note(format!("did you mean `{v}`?")),
            None => d.with_edit(span, "_").with_note("`_` takes the other values; a new name here is one misspelt"),
        });
    }

    /// The failure in `Err(..)`. A name that an error of the program has would bind there and match every one.
    fn caught(&mut self, args: &'p [PatArg], span: Span) -> Vec<(&'p str, Type)> {
        for a in args {
            if let Pattern::Bind(n, _) = &a.pattern
                && self.it.errors_named().contains(n.as_str())
            {
                let d = Diag::error("E-NAME-AMBIG", span, format!("`{n}` is an error of the program"))
                    .with_note(format!("in `Err({n})` it is a new name, which every error matches: bind another"));
                self.wrong(d);
            }
        }
        vec![("error", Type::Failure)]
    }

    /// `NotHeld` or `Taken(by)` in `Err(..)`.
    fn error(&mut self, pattern: &'p Pattern, error: &'p ErrorRef, args: &'p [PatArg], value: &Type, span: Span) {
        let fields = match error.ty.map(|t| &self.p.ty(t).def) {
            Some(TypeDef::Record(fields)) => fields.as_slice(),
            _ => &[],
        };
        let mut data: Vec<_> = fields.iter().map(|f| (f.name.as_str(), erase(self.p, &f.ty, &[]))).collect();
        if !matches!(self.known(value), Type::Failure | Type::Never | Type::Error) {
            self.pattern_mismatch(pattern, span, value, &Type::Failure);
            data.clear();
        } else if !self.it.errors_named().contains(&error.name) {
            let d = Diag::error("E-NAME-UNKNOWN", error.span, format!("nothing fails with `{}`", error.name));
            let near = nearest(&error.name, self.it.errors_named().iter());
            self.wrong(near.into_iter().fold(d, |d, n| d.with_edit(error.span, n)));
        } else if error.ty.is_none() && !args.is_empty() {
            self.no_data(error, args, span);
        }
        // What has no type here is a mistake that was told: its names fit everywhere.
        self.pattern_args(args, &data);
    }

    /// `Err(Taken(n))` where `Taken` is only a name behind a `fail`: nothing says what type `n` has.
    fn no_data(&mut self, error: &ErrorRef, args: &[PatArg], span: Span) {
        let what = format!("`{0}` is only a name, so it has no data: `type {0}(..);` declares it", error.name);
        let d = Diag::error("E-TYPE-ARITY", span, what);
        let given = self.it.given_with(&error.name).filter(|given| given.len() == args.len());
        let field = |(i, x): (usize, &&'p Expr)| {
            let t = self.it.typed.ty(x)?.clone();
            let t = self.known(&t).written()?;
            Some(format!("{}: {}", field_name(x, i), written(self.p, &t)))
        };
        let fields = given.and_then(|given| given.iter().enumerate().map(field).collect::<Option<Vec<_>>>());
        let at = Span { hi: self.decl.span.lo, ..self.decl.span };
        self.wrong(match fields {
            Some(fields) => d.with_edit(at, format!("type {}({});\n\n", error.name, fields.join(", "))),
            None => d,
        });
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
                            .with_note(format!(
                                "a reply has one type for all the rules of a trace, also where `.event.is({other}(..))` stands \
                                 beside it: write `Ok(_)` and ask what became of the state, or ask the reply in a law of \
                                 its own over `Trace[{other}]`"
                            ));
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

/// What a field is called that holds `x`: as the local or the field it is, else by its place.
fn field_name(x: &Expr, i: usize) -> String {
    match &x.kind {
        ExprKind::Local(name) | ExprKind::Prop { name, .. } => name.to_string(),
        _ => ["what", "with", "more"].get(i).map_or_else(|| format!("part_{i}"), ToString::to_string),
    }
}
