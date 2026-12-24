//! Lowering patterns. A name already in scope compares; a new one binds.

use super::Lowerer;
use super::core::CORE;
use super::cx::{Cx, R};
use super::expr::call::{slots_of, written};
use super::names::{Core, Named};
use super::scope::{Binding, LookupError};
use crate::error::IrError;
use crate::expr::*;
use crate::ids::DeclRef;
use crate::names::NameTarget;
use crate::num::Num;
use crate::program::{ERR_TAG, NONE_TAG};
use spec_lang_syntax::Span;
use spec_lang_syntax::ast::{self, BinOp as AB, ExprKind as AK, UnOp as AU};

impl Lowerer {
    /// Lower a pattern; names it binds are pushed on `cx` and listed in `binds`.
    pub(crate) fn lower_pattern(&mut self, cx: &mut Cx, e: &ast::Expr, binds: &mut Vec<String>) -> R<Pattern> {
        match &e.kind {
            AK::Name(n) if n == "_" => Ok(Pattern::Wild),
            AK::Name(n) => match self.resolve(cx, n, e.span) {
                Ok(Named::Local) => {
                    cx.reads(n, e.span);
                    Ok(Pattern::Value(Expr::new(ExprKind::Local(cx.called(n, e.span)), e.span)))
                }
                Ok(Named::Bind(Binding::Variant(ty, tag))) => {
                    Ok(Pattern::Variant { ty, tag, args: Vec::new(), span: e.span })
                }
                Ok(Named::Bind(Binding::Decl(DeclRef::Const(_)))) => Ok(Pattern::Value(self.lower_expr(cx, e)?)),
                Ok(Named::Core(Core::True | Core::False)) => Ok(Pattern::Value(self.lower_expr(cx, e)?)),
                Ok(Named::Core(Core::None)) => {
                    Ok(Pattern::Variant { ty: self.prog.option_type, tag: NONE_TAG, args: Vec::new(), span: e.span })
                }
                Ok(_) => {
                    let d = IrError::error("E-NAME-KIND", e.span, format!("`{n}` cannot be a pattern"));
                    Err(self.computed(cx, e, d))
                }
                Err(LookupError::Ambiguous) => Err(self.unresolved(cx, n, e.span, LookupError::Ambiguous)),
                // Only a variant begins with a capital letter, so this is one that nobody declares.
                Err(LookupError::Unknown) if n.starts_with(char::is_uppercase) => {
                    let d = self.no_variant(cx, n, e.span);
                    let new = "a name that a pattern binds begins with a small letter";
                    Err(if d.edits.is_empty() { d.with_note(new) } else { d })
                }
                Err(LookupError::Unknown) => {
                    let is = self.push_local(cx, n, false, e.span);
                    binds.push(is.to_string());
                    Ok(Pattern::Bind(is, e.span))
                }
            },
            // `units.Kilo`, `units.kilo`: a name of another module.
            AK::Field(..) if let Some(named) = self.binding_of(cx, e) => match named? {
                Binding::Variant(ty, tag) => Ok(Pattern::Variant { ty, tag, args: Vec::new(), span: e.span }),
                Binding::Decl(DeclRef::Const(_)) => Ok(Pattern::Value(self.lower_expr(cx, e)?)),
                _ => {
                    let what = format!("`{}` cannot be a pattern", self.prog.snippet(e.span));
                    Err(IrError::error("E-NAME-KIND", e.span, what))
                }
            },
            AK::Num(_) | AK::Text(_) => Ok(Pattern::Value(self.lower_expr(cx, e)?)),
            AK::Unary(AU::Neg, x) if matches!(x.kind, AK::Num(_)) => Ok(Pattern::Value(self.lower_expr(cx, e)?)),
            AK::Group { args, .. } if args.is_empty() => Ok(Pattern::Value(self.lower_expr(cx, e)?)),
            AK::Group { args, trailing_comma } => {
                no_item_names(args)?;
                if let ([one], false) = (args.as_slice(), trailing_comma) {
                    return self.lower_pattern(cx, &one.value, binds);
                }
                let items = args.iter().map(|a| self.lower_pattern(cx, &a.value, binds));
                Ok(Pattern::Tuple(items.collect::<R<_>>()?, e.span))
            }
            AK::Binary(op @ (AB::RangeIncl | AB::RangeExcl), lo, hi) => {
                let (lo, hi) = (self.end_of(cx, lo)?, self.end_of(cx, hi)?);
                Ok(Pattern::Range { lo, hi, inclusive: *op == AB::RangeIncl, span: e.span })
            }
            AK::Fail(x) => Err(self.fail_pattern(e, x.span)),
            AK::Call(callee, args) => {
                if callee.as_name() == Some("fail") && !cx.is_local("fail", callee.span) {
                    return Err(self.fail_pattern(e, callee.span));
                }
                let target = match &callee.kind {
                    AK::Name(n) => match self.resolve(cx, n, callee.span) {
                        Ok(Named::Core(k @ (Core::Some | Core::Ok | Core::Err))) => match self.core_variant(k) {
                            Callee::Variant(t, tag) => Some(Ok(Binding::Variant(t, tag))),
                            _ => None,
                        },
                        _ => self.head_of(cx, callee),
                    },
                    _ => self.binding_of(cx, callee),
                };
                match target {
                    Some(Ok(Binding::Variant(ty, tag))) => {
                        let is_err = (ty, tag) == (self.prog.result_type, ERR_TAG);
                        let args = self.pat_args(Callee::Variant(ty, tag), args, |it, x| {
                            if is_err { it.lower_error_pattern(cx, x, binds) } else { it.lower_pattern(cx, x, binds) }
                        })?;
                        Ok(Pattern::Variant { ty, tag, args, span: e.span })
                    }
                    Some(Ok(Binding::Decl(DeclRef::Type(ty)))) if self.sigs.contains_key(&Callee::Record(ty)) => {
                        let args = self.pat_args(Callee::Record(ty), args, |it, x| it.lower_pattern(cx, x, binds))?;
                        Ok(Pattern::Record { ty, args, span: e.span })
                    }
                    Some(Ok(Binding::Decl(DeclRef::Rule(rule)))) => {
                        let args = self.pat_args(Callee::Rule(rule), args, |it, x| it.lower_pattern(cx, x, binds))?;
                        Ok(Pattern::Call { rule, args, span: e.span })
                    }
                    Some(Err(d)) => Err(d),
                    None if callee.as_name().is_some_and(|n| n.starts_with(char::is_uppercase)) => {
                        Err(self.no_variant(cx, callee.as_name().unwrap_or_default(), callee.span))
                    }
                    _ => Err(self.no_pattern(cx, e)),
                }
            }
            _ => Err(self.no_pattern(cx, e)),
        }
    }

    /// The pattern of a parameter: every value of its type fits it, and each of its names is new.
    pub(super) fn lower_whole_pattern(&mut self, cx: &mut Cx, e: &ast::Expr) -> R<Pattern> {
        let part = |it: &Self| {
            let what = format!("a parameter takes every value, and `{}` only some", it.prog.snippet(e.span));
            Err(IrError::error("E-MATCH-MISSING", e.span, what)
                .with_note("take the value by a name, and ask it in the body: `x => { match x { .. } }`"))
        };
        match &e.kind {
            AK::Name(n) if n == "_" => Ok(Pattern::Wild),
            AK::Name(n) => match self.resolve(cx, n, e.span) {
                Ok(Named::Bind(Binding::Variant(..)) | Named::Core(Core::True | Core::False | Core::None)) => {
                    part(self)
                }
                Err(LookupError::Unknown) if n.starts_with(char::is_uppercase) => Err(self.no_variant(cx, n, e.span)),
                _ => Ok(Pattern::Bind(self.bind_local(cx, n, false, e.span)?, e.span)),
            },
            AK::Group { args, .. } if args.is_empty() => Ok(Pattern::Value(self.lower_expr(cx, e)?)),
            AK::Group { args, trailing_comma } => {
                no_item_names(args)?;
                if let ([one], false) = (args.as_slice(), trailing_comma) {
                    return self.lower_whole_pattern(cx, &one.value);
                }
                let items = args.iter().map(|a| self.lower_whole_pattern(cx, &a.value));
                Ok(Pattern::Tuple(items.collect::<R<_>>()?, e.span))
            }
            AK::Call(callee, args) => match self.head_of(cx, callee) {
                Some(Ok(Binding::Decl(DeclRef::Type(ty)))) if self.sigs.contains_key(&Callee::Record(ty)) => {
                    let args = self.pat_args(Callee::Record(ty), args, |it, x| it.lower_whole_pattern(cx, x))?;
                    Ok(Pattern::Record { ty, args, span: e.span })
                }
                Some(Err(d)) => Err(d),
                _ => part(self),
            },
            _ => part(self),
        }
    }

    /// What stands before the parentheses of a pattern. A record of core is there too, `Entry(key, value)`: the program
    /// makes none, and takes apart what it is given.
    fn head_of(&self, cx: &Cx, callee: &ast::Expr) -> Option<R<Binding>> {
        self.binding_of(cx, callee).or_else(|| {
            let record = self.scopes.member(CORE, callee.as_name()?)?;
            let Binding::Decl(d @ DeclRef::Type(t)) = record else { return None };
            self.sigs.contains_key(&Callee::Record(t)).then(|| {
                self.record(callee.span, NameTarget::Decl(d));
                Ok(record)
            })
        })
    }

    /// An end of a range in a pattern: a number that is written, or one made of constants.
    fn end_of(&self, cx: &Cx, e: &ast::Expr) -> R<Num> {
        let parsed = match &e.kind {
            AK::Num(text) => Num::parse(text),
            AK::Unary(AU::Neg, x) if let AK::Num(text) = &x.kind => {
                Num::parse(text).map(|n| Num { mant: -n.mant, ..n })
            }
            _ => return self.const_int(cx.module, e).map(Num::from),
        };
        parsed.map_err(|_| IrError::error("E-CLAIM", e.span, "a number beyond 128 bits"))
    }

    fn no_pattern(&self, cx: &Cx, e: &ast::Expr) -> IrError {
        let d = IrError::error("E-TYPE-MISMATCH", e.span, format!("`{}` is no pattern", self.prog.snippet(e.span)))
            .with_expected(
                "a literal, a range, a name, a variant, a record, a tuple or the call of a rule",
                "an expression",
            );
        self.computed(cx, e, d)
    }

    /// Where a computed value stands in a pattern: a new name takes what is there, and it is compared behind the
    /// pattern. In an `.is(..)` that is an edit; an arm has a value of its own to ask it in.
    fn computed(&self, cx: &Cx, e: &ast::Expr, d: IrError) -> IrError {
        let Some(asks) = cx.asks else {
            return d.with_note("what is computed is asked in the arm: `x => if .. then .. else ..;`");
        };
        let called = match &e.kind {
            AK::Field(_, name) => name.name.as_str(),
            _ => "x",
        };
        let is_free = |name: &str| matches!(self.resolve(cx, name, e.span), Err(LookupError::Unknown));
        let numbered = (2..).map(|n| format!("{called}_{n}"));
        let Some(name) = std::iter::once(called.to_string()).chain(numbered).find(|name| is_free(name)) else {
            return d;
        };
        let (before, after) = (Span { hi: e.span.lo, ..asks }, Span { lo: e.span.hi, ..asks });
        let [before, value, after] = [before, e.span, after].map(|at| self.prog.snippet(at));
        if let (Some(of), ")") = (before.trim_end().strip_suffix(".is("), after.trim_start()) {
            return d.with_edit(asks, format!("({of} == {value})")).with_note("two values are compared by `==`");
        }
        d.with_edit(asks, format!("({before}{name}{after} and {name} == {value})"))
            .with_note("in a pattern a new name takes what is there, and what is computed is compared behind it")
    }

    fn no_variant(&self, cx: &Cx, name: &str, at: Span) -> IrError {
        let d = IrError::error("E-NAME-UNKNOWN", at, format!("no variant `{name}` in scope"));
        match self.nearest_variant(cx, name) {
            Some(v) => d.with_edit(at, v.clone()).with_note(format!("did you mean `{v}`?")),
            None => d,
        }
    }

    /// The arguments of a constructor's or a rule's pattern. It may leave fields out, but names none that is not there.
    fn pat_args(
        &mut self,
        c: Callee,
        args: &[ast::Arg],
        mut one: impl FnMut(&mut Self, &ast::Expr) -> R<Pattern>,
    ) -> R<Vec<PatArg>> {
        let fields: Vec<&str> = self.sigs.get(&c).into_iter().flatten().map(|(name, _)| name.as_str()).collect();
        slots_of(&fields, written(args))?;
        let arg =
            |a: &ast::Arg| Ok(PatArg { name: a.name.as_ref().map(|n| n.name.clone()), pattern: one(self, &a.value)? });
        args.iter().map(arg).collect()
    }

    /// What stands in `Err(..)`. A name after `fail` declares itself, so it is in scope here and compares: one with a
    /// capital is an error's, any other binds whichever error it is.
    fn lower_error_pattern(&mut self, cx: &mut Cx, e: &ast::Expr, binds: &mut Vec<String>) -> R<Pattern> {
        let (word, args) = match &e.kind {
            AK::Call(callee, args) => (&**callee, args.as_slice()),
            _ => (e, &[][..]),
        };
        let is_error = match &word.kind {
            AK::Name(name) => name.starts_with(char::is_uppercase) && !cx.is_local(name, word.span),
            _ => true,
        };
        let Some(error) = self.error_at(cx, word).filter(|_| is_error) else {
            return self.lower_pattern(cx, e, binds);
        };
        let error = error?;
        let name = &error.name;
        let args = match error.ty {
            Some(t) => self.pat_args(Callee::Record(t), args, |it, x| it.lower_pattern(cx, x, binds))?,
            None => {
                let one = |a: &ast::Arg| match &a.name {
                    Some(n) => {
                        Err(IrError::error("E-TYPE-ARITY", n.span, format!("nothing names the data of `{name}`"))
                            .with_note(format!("declare it: `type {name}({}: T);`", n.name)))
                    }
                    None => Ok(PatArg { name: None, pattern: self.lower_pattern(cx, &a.value, binds)? }),
                };
                args.iter().map(one).collect::<R<_>>()?
            }
        };
        Ok(Pattern::Failure { error, args, span: e.span })
    }

    /// `fail(p)` is not a pattern: a reply is `Ok(v)` or `Err(e)` (card, Traces).
    fn fail_pattern(&self, e: &ast::Expr, fail_word: spec_lang_syntax::Span) -> IrError {
        let text = self.prog.snippet(e.span);
        let fixed = text.strip_prefix("fail").map(|rest| format!("Err{rest}")).unwrap_or_else(|| "Err(_)".into());
        IrError::error("E-NAME-KIND", fail_word, "`fail(...)` is not a pattern: a refused reply is `Err(_)`")
            .with_edit(e.span, fixed)
    }
}

/// How many ways through its `|` one pattern has at most.
const MOST_SIDES: usize = 256;

/// The patterns that `e` stands for, one for each way through its `|`: `Some(1 | 2)` is `Some(1)` and `Some(2)`.
pub(super) fn sides_of(e: &ast::Expr) -> R<Vec<ast::Expr>> {
    let of_args = |args: &[ast::Arg]| {
        args.iter().try_fold(vec![Vec::new()], |ways: Vec<Vec<ast::Arg>>, a| {
            let sides = sides_of(&a.value)?;
            if ways.len() * sides.len() > MOST_SIDES {
                let what = format!("this pattern has more than {MOST_SIDES} ways through its `|`");
                return Err(
                    IrError::error("E-KIND-FORM", e.span, what).with_note("ask one part of the value at a time")
                );
            }
            let with = |way: &Vec<ast::Arg>, value: &ast::Expr| {
                way.iter().cloned().chain([ast::Arg { value: value.clone(), ..a.clone() }]).collect()
            };
            Ok(ways.iter().flat_map(|way| sides.iter().map(move |value| with(way, value))).collect())
        })
    };
    Ok(match &e.kind {
        AK::Binary(AB::Bar, l, r) => sides_of(l)?.into_iter().chain(sides_of(r)?).collect(),
        AK::Call(callee, args) => {
            let ways = of_args(args)?.into_iter();
            ways.map(|args| ast::Expr { kind: AK::Call(callee.clone(), args), span: e.span }).collect()
        }
        AK::Group { args, trailing_comma } => {
            let of = |args| AK::Group { args, trailing_comma: *trailing_comma };
            of_args(args)?.into_iter().map(|args| ast::Expr { kind: of(args), span: e.span }).collect()
        }
        _ => vec![e.clone()],
    })
}

/// `(x: a)`: an item of a tuple has a position, not a name.
pub(super) fn no_item_names(items: &[ast::Arg]) -> R<()> {
    match items.iter().find_map(|a| a.name.as_ref()) {
        Some(n) => Err(IrError::error("E-TYPE-ARITY", n.span, "a tuple's items have no names")
            .with_note("take them by position, or declare a record: `type Point(x: Int, y: Int);`")),
        None => Ok(()),
    }
}
