//! Calls: what is called, and its arguments in parameter order.

use crate::error::IrError;
use crate::expr::*;
use crate::ids::*;
use crate::lower::Lowerer;
use crate::lower::cx::{BodyKind, Cx, R};
use crate::lower::names::{Core, Named, nearest};
use crate::lower::pattern::no_item_names;
use crate::lower::scope::{Binding, LookupError};
use crate::name::Name;
use crate::native::{CheckOp, Native};
use crate::num::Word;
use crate::program::Program;
use crate::shape::open;
use crate::ty::Ty;
use spec_lang_syntax::Span;
use spec_lang_syntax::ast::{self, ExprKind as AK};

impl Lowerer {
    /// `Id(1)`, `Token("t1")`, in tests and constants. A program asks the world for one: `Id.fresh()`, `random.token()`.
    fn lower_made(&mut self, cx: &mut Cx, callee: Callee, args: &[ast::Arg], span: Span) -> R<Expr> {
        let (makes, param, takes) = match callee {
            Callee::Id => ("`Id(..)` makes an id up", "n", "`Id(..)` takes one number: `Id(1)`"),
            _ => ("`Token(..)` makes a token up", "text", "`Token(..)` takes one text: `Token(\"t1\")`"),
        };
        if !matches!(cx.body, BodyKind::Test | BodyKind::Value) {
            let d = IrError::error("E-EFFECT-KIND", span, format!("{makes}: only a test or a constant may"));
            return Err(d.with_note("take it from a `state`, or as a parameter where nobody outside says what it is"));
        }
        slots_of(&[param], written(args))?;
        let [x] = args else { return Err(IrError::error("E-TYPE-ARITY", span, takes)) };
        let args = Args::positional(vec![self.lower_expr(cx, &x.value)?]);
        Ok(Expr::new(ExprKind::Call { callee, targs: Vec::new(), args }, span))
    }

    pub(super) fn lower_call(&mut self, cx: &mut Cx, callee: &ast::Expr, args: &[ast::Arg], span: Span) -> R<Expr> {
        if let Some(Native::Check(CheckOp::Raised)) = self.natives.get(&(callee.span.file, callee.span.lo))
            && let [ast::Arg { value, .. }] = args
        {
            return match self.binding_of(cx, value) {
                Some(Ok(Binding::Decl(DeclRef::Type(error)))) => Ok(self.raised(error, span)),
                _ => Err(IrError::error("E-LIB-FORM", span, "only a type is raised, and this use declares none")),
            };
        }
        if let AK::Group { args: inside, trailing_comma: false } = &callee.kind
            && let [ast::Arg { name: None, value, .. }] = inside.as_slice()
        {
            return self.lower_call(cx, value, args, span);
        }
        if let AK::Name(n) = &callee.kind {
            match self.resolve(cx, n, callee.span) {
                Ok(Named::Local) if n == "old" && cx.before.is_some() => {
                    let what = "`old` in a `@post` is a value before the body, and a parameter is called so";
                    return Err(IrError::error("E-NAME-SHADOW", callee.span, what).with_note("rename the parameter"));
                }
                Ok(Named::Local) => return self.call_value(cx, callee, args, span),
                Ok(Named::Core(Core::Token)) => return self.lower_made(cx, Callee::Token, args, span),
                Ok(Named::Core(Core::Set)) => {
                    return Ok(Expr::new(ExprKind::SetOf(self.lower_positional(cx, args)?), span));
                }
                Ok(Named::Core(Core::Map)) => return self.lower_map(cx, args, span),
                Ok(Named::Core(Core::Id)) => return self.lower_made(cx, Callee::Id, args, span),
                Ok(Named::Core(k @ (Core::Ok | Core::Err))) if let [ast::Arg { name: None, value, .. }] = args => {
                    return Err(self.no_value(matches!(k, Core::Err), value, span));
                }
                Ok(Named::Core(k @ (Core::Some | Core::Ok | Core::Err))) => {
                    return self.bound_call(cx, self.core_variant(k), args, span);
                }
                Err(LookupError::Unknown) => {
                    if let Some(wait) = self.lower_wait(cx, n, args, span)? {
                        return Ok(wait);
                    }
                }
                _ => {}
            }
        }
        if let AK::Index(of, targs) = &callee.kind
            && let Some(Ok(Binding::Decl(d @ (DeclRef::Fn(_) | DeclRef::Rule(_) | DeclRef::Type(_))))) =
                self.binding_of(cx, of)
        {
            return self.lower_instance(cx, d, of, targs, args, span);
        }
        // `nobody[Int](x)`: what stands in the brackets may be a type, which is no value.
        if let AK::Index(of, _) = &callee.kind
            && let Some(n) = of.as_name()
            && Word::named(n).is_none()
            && matches!(self.resolve(cx, n, of.span), Err(LookupError::Unknown))
        {
            return Err(self.unknown_name(cx, n, of.span));
        }
        if let AK::Field(recv, name) = &callee.kind
            && let Some(effect) = self.effect_of(cx, recv, name, true, span)?
        {
            return self.bound_call(cx, Callee::Effect(effect), args, span);
        }
        if let Some(call) = self.world_call(cx, callee, args, span)? {
            return Ok(call);
        }
        if let AK::Field(recv, name) = &callee.kind
            && let Some(access) = self.device_call(cx, (recv, name), args, span)?
        {
            return Ok(access);
        }
        if let Some(b) = self.binding_of(cx, callee) {
            if cx.before.is_some() && callee.as_name() == Some("old") {
                return Err(self.meant_twice(cx, "old", callee.span, "in a `@post` is a value before the body"));
            }
            let c = match b? {
                Binding::Decl(DeclRef::Fn(f)) => Callee::Fn(f),
                Binding::Decl(DeclRef::Rule(r)) => Callee::Rule(r),
                Binding::Decl(DeclRef::Type(t)) if self.sigs.contains_key(&Callee::Record(t)) => Callee::Record(t),
                Binding::Variant(t, tag) => Callee::Variant(t, tag),
                _ => return Err(IrError::error("E-NAME-KIND", callee.span, "this cannot be called")),
            };
            return self.bound_call(cx, c, args, span);
        }
        if let AK::Name(n) = &callee.kind {
            if n == "try_call" {
                return self.lower_try_call(cx, args, span);
            }
            if n == "old" {
                return self.lower_old(cx, args, span);
            }
            if n == "Array" {
                return match args {
                    [one] if one.name.as_ref().is_some_and(|n| n.name == "fill") => {
                        let x = Box::new(self.lower_expr(cx, &one.value)?);
                        Ok(Expr::new(ExprKind::ArrayFill(x), span))
                    }
                    _ => Err(IrError::error("E-TYPE-ARITY", span, "an array starts with one value everywhere")
                        .with_expected("Array(fill: x)", self.prog.snippet(span))),
                };
            }
            return match Word::named(n) {
                Some(word) => self.of_word(cx, Callee::Word(word), args, span),
                None => Err(self.unknown_call(cx, n, callee.span, args, span)),
            };
        }
        let AK::Field(recv, name) = &callee.kind else { return self.call_value(cx, callee, args, span) };
        if let Some(math @ ("Math" | "math")) = recv.as_name()
            && self.binding_of(cx, recv).is_none()
        {
            let d = self.unknown_call(cx, &name.name, recv.span, args, span);
            return Err(if d.edits.is_empty() { self.unknown_name(cx, math, recv.span) } else { d });
        }
        if let Some(word) = recv.as_name().and_then(Word::named)
            && self.binding_of(cx, recv).is_none()
        {
            return match name.name.as_str() {
                "wrap" => self.of_word(cx, Callee::OnType(word, OnType::Wrap), args, span),
                "of_bytes" => self.of_bytes(cx, word, args, span),
                other => {
                    let what = format!("the type {} has no `{other}`", word.name());
                    let note = format!("it has `{0}.wrap(n)` and `{0}.of_bytes(b, little)`", word.name());
                    Err(IrError::error("E-TYPE-MISMATCH", name.span, what).with_note(note))
                }
            };
        }
        match name.name.as_str() {
            "is" => self.lower_is(cx, recv, args, span),
            "with" => {
                let recv = Box::new(self.lower_expr(cx, recv)?);
                let mut fields = Vec::new();
                for a in args {
                    let Some(n) = &a.name else {
                        return Err(IrError::error(
                            "E-TYPE-ARITY",
                            a.span,
                            "`.with` takes named fields: `x.with(f: v)`",
                        ));
                    };
                    fields.push((Name::new(&n.name), self.lower_expr(cx, &a.value)?));
                }
                Ok(Expr::new(ExprKind::With { recv, fields }, span))
            }
            "live"
                if let [one] = args
                    && one.name.is_none()
                    && let Some(Ok(Binding::Decl(DeclRef::Type(ty)))) = self.binding_of(cx, &one.value) =>
            {
                let world = Box::new(self.lower_expr(cx, recv)?);
                Ok(Expr::new(ExprKind::LiveValues { world, ty }, span))
            }
            m if self.prog.core.members.changes_place(m) => {
                let text = format!("`{m}` changes a place and returns nothing: use it as a statement");
                let d = IrError::error("E-PLACE-ASSIGN", span, text);
                // `A => xs.push(1);` and `rule add() = xs.push(1);`: the statement lacks its block.
                let source = self.prog.sources.get(span.file).map_or("", |f| f.text.as_str());
                let before = source.get(..span.lo as usize).unwrap_or("").trim_end();
                let is_ended = source.get(span.hi as usize..).is_some_and(|rest| rest.starts_with(';'));
                Err(if is_ended && (before.ends_with("=>") || before.ends_with(") =")) {
                    let end = span.hi + 1;
                    d.with_edit(Span { hi: span.lo, ..span }, "{ ").with_edit(Span { lo: end, hi: end, ..span }, " }")
                } else {
                    d
                })
            }
            m => {
                if let Some(live) = self.liveness(cx, recv, name, args, span) {
                    return live;
                }
                let of = recv;
                let recv = Box::new(self.lower_expr(cx, recv)?);
                if recv.is_wrong() {
                    // What it is may know words of its own: `net.drop(1, leg: request)`.
                    let words = args.iter().filter(|a| a.value.as_name().is_some()).map(|a| a.value.span);
                    self.lose(words);
                }
                let members = &self.prog.core.members;
                // A member that nothing has is told by the type of `recv`: `it` is what one would be handed, if no other
                // call hands it.
                let is_nowhere =
                    !members.has(m) && self.prog.members_named(m).next().is_none() && !cx.is_local("it", name.span);
                let takes_fn = members.takes_fn(m) || is_nowhere;
                // A member that the program declares may keep what it is given.
                let at_once = takes_fn && self.prog.members_named(m).next().is_none();
                let mut out = Vec::new();
                for (i, a) in args.iter().enumerate() {
                    if at_once && (matches!(a.value.kind, AK::Lambda(..)) || self.mentions_it(&a.value)) {
                        cx.runs_the_next_lambda();
                    }
                    let (around, from) = (cx.visits.len(), self.told());
                    cx.visits.extend(self.visit(cx, of, &a.value).filter(|_| takes_fn));
                    let value = if let Some(choice) = self.member_choice(m, i, a) {
                        Ok(choice)
                    } else if takes_fn && self.mentions_it(&a.value) {
                        self.implicit_lambda(cx, &a.value)
                    } else {
                        self.lower_arg(cx, &a.value)
                    };
                    cx.visits.truncate(around);
                    let as_lambda = |lw: &Self, d| if takes_fn { lw.as_lambda(cx, &a.value, d) } else { d };
                    let value = self.worded(from, value, as_lambda)?;
                    out.push(Arg { name: a.name.as_ref().map(|n| n.name.clone()), value, span: a.span });
                }
                Ok(Expr::new(ExprKind::Method { recv, name: Name::new(m), args: out }, span))
            }
        }
    }

    /// A call of a function that an expression gives: a local, a lambda where it stands, `adder(2)(n)`.
    fn call_value(&mut self, cx: &mut Cx, callee: &ast::Expr, args: &[ast::Arg], span: Span) -> R<Expr> {
        if matches!(callee.kind, AK::Lambda(..)) {
            cx.runs_the_next_lambda();
        }
        let callee = Box::new(self.lower_expr(cx, callee)?);
        let args = self.lower_positional(cx, args)?;
        Ok(Expr::new(ExprKind::CallValue { callee, args }, span))
    }

    /// `u8(n)`, `u8.wrap(n)`.
    fn of_word(&mut self, cx: &mut Cx, callee: Callee, args: &[ast::Arg], span: Span) -> R<Expr> {
        let args = self.lower_positional(cx, args)?;
        if args.len() != 1 {
            return Err(IrError::error("E-TYPE-ARITY", span, "a conversion takes one Int"));
        }
        Ok(Expr::new(ExprKind::Call { callee, targs: Vec::new(), args: Args::positional(args) }, span))
    }

    /// `u32.of_bytes(b, little)`.
    fn of_bytes(&mut self, cx: &mut Cx, word: Word, args: &[ast::Arg], span: Span) -> R<Expr> {
        let slots = slots_of(&["b", "e"], written(args))?;
        let mut out = Args::none(2);
        for (a, slot) in args.iter().zip(slots) {
            let value = match self.member_choice("of_bytes", slot, a) {
                Some(choice) => choice,
                None => self.lower_expr(cx, &a.value)?,
            };
            out.give(slot, value);
        }
        if out.iter().any(Option::is_none) {
            let what = format!("`{}.of_bytes(b, e)` takes bytes, and `little` or `big`", word.name());
            return Err(IrError::error("E-TYPE-ARITY", span, what));
        }
        let callee = Callee::OnType(word, OnType::OfBytes);
        Ok(Expr::new(ExprKind::Call { callee, targs: Vec::new(), args: out }, span))
    }

    /// The argument `at` of a member `name`, when it is a word that core gives a meaning there: `floor`.
    fn member_choice(&self, name: &str, at: usize, a: &ast::Arg) -> Option<Expr> {
        let named = a.name.as_ref().map(|n| n.name.as_str());
        self.prog.core.members.asked(name, at, named).find_map(|ty| self.core_choice(ty, &a.value))
    }

    /// `first[Int](xs)`: a call that writes the type arguments.
    fn lower_instance(
        &mut self,
        cx: &mut Cx,
        d: DeclRef,
        of: &ast::Expr,
        targs: &[ast::Arg],
        args: &[ast::Arg],
        span: Span,
    ) -> R<Expr> {
        let (callee, generics) = match d {
            DeclRef::Fn(f) => (Callee::Fn(f), self.prog.func(f).generics.clone()),
            DeclRef::Rule(r) => (Callee::Rule(r), self.prog.rule(r).generics.clone()),
            DeclRef::Type(t) if self.sigs.contains_key(&Callee::Record(t)) => {
                (Callee::Record(t), self.prog.ty(t).generics.clone())
            }
            _ => return Err(IrError::error("E-NAME-KIND", of.span, "this cannot be called")),
        };
        no_item_names(targs)?;
        let targs = self.type_args(cx.module, &generics, targs, of, of.span)?;
        let call = self.bound_call(cx, callee, args, span)?;
        let ExprKind::Call { callee, args, .. } = call.kind else { return Ok(call) };
        Ok(Expr::new(ExprKind::Call { callee, targs, args }, span))
    }

    fn lower_map(&mut self, cx: &mut Cx, args: &[ast::Arg], span: Span) -> R<Expr> {
        let mut out = Vec::new();
        for a in args {
            let AK::Arrow(k, v) = &a.value.kind else {
                return Err(IrError::error("E-TYPE-MISMATCH", a.span, "`Map(...)` takes `key -> value` pairs")
                    .with_expected("key -> value", self.prog.snippet(a.span).to_string()));
            };
            out.push((self.lower_expr(cx, k)?, self.lower_expr(cx, v)?));
        }
        Ok(Expr::new(ExprKind::MapOf(out), span))
    }

    /// `Ok(v)` and `Err(e)`, which a pattern finds in a reply. A body and a test say the value itself, or `fail`.
    fn no_value(&self, is_err: bool, inside: &ast::Expr, span: Span) -> IrError {
        let before = self.prog.sources.get(span.file).and_then(|f| f.text.get(..span.lo as usize)).unwrap_or("");
        let before = before.trim_end();
        let (inside, whole) = (self.prog.snippet(inside.span), self.prog.snippet(span));
        if before.ends_with("==") || before.ends_with("!=") {
            let what = "a reply is no value that `==` compares";
            return IrError::error("E-TYPE-MISMATCH", span, what)
                .with_note(format!("a pattern asks what it is: `s.reply.is({whole})`"));
        }
        if !is_err {
            return IrError::error("E-TYPE-MISMATCH", span, "a call gives its value as it is").with_edit(span, inside);
        }
        // `return Err(Short);` is `fail Short;`.
        let lo = before.strip_suffix("return").and_then(|kept| u32::try_from(kept.len()).ok()).unwrap_or(span.lo);
        IrError::error("E-TYPE-MISMATCH", span, "a refusal is no value: it is a `fail`")
            .with_edit(Span { lo, ..span }, format!("fail {inside}"))
    }

    pub(crate) fn bound_call(&mut self, cx: &mut Cx, c: Callee, args: &[ast::Arg], span: Span) -> R<Expr> {
        if let Callee::Rule(r) = c {
            self.may_call(cx.body, r, span)?;
        }
        let args = self.bind_args(cx, c, args, span)?;
        Ok(Expr::new(ExprKind::Call { callee: c, targs: Vec::new(), args }, span))
    }

    /// Arguments by parameter: positional first, then by name; a
    /// missing parameter takes its default or is an error.
    pub(crate) fn bind_args(&mut self, cx: &mut Cx, c: Callee, args: &[ast::Arg], span: Span) -> R<Args> {
        let sig = self.sigs.get(&c).cloned().unwrap_or_default();
        // `net.drop(1, leg: request)`, `share(n, floor)`: a word that core gives a meaning there; `twice(it + 1)`: `it`.
        let asked: Vec<Ty> = match c {
            Callee::Effect(e) => {
                let params = self.prog.effect_op(e).and_then(|op| op.params.as_ref());
                params.into_iter().flatten().map(|p| p.ty.clone()).collect()
            }
            Callee::Fn(f) => self.prog.func(f).params.iter().map(|p| p.ty.clone()).collect(),
            _ => Vec::new(),
        };
        let params = self.written.get(&c).cloned().unwrap_or_default();
        self.bind_asked(cx, &sig, &asked, args, (span, &params))
    }

    /// [`Self::bind_args`] against an explicit parameter list.
    pub(crate) fn bind_with(&mut self, cx: &mut Cx, sig: &[(String, bool)], args: &[ast::Arg], span: Span) -> R<Args> {
        self.bind_asked(cx, sig, &[], args, (span, &[]))
    }

    /// `span` is where the call stands, `params` where each parameter it gives a value to is written.
    fn bind_asked(
        &mut self,
        cx: &mut Cx,
        sig: &[(String, bool)],
        asked: &[Ty],
        args: &[ast::Arg],
        (span, params): (Span, &[Span]),
    ) -> R<Args> {
        let takes = |p: &Program, d: IrError| match params {
            [] => d,
            _ => {
                let each: Vec<String> = params.iter().map(|at| one_line(p.snippet(*at))).collect();
                d.with_note(format!("it takes `{}`", each.join(", ")))
            }
        };
        let mut slots = Args::none(sig.len());
        let names: Vec<&str> = sig.iter().map(|(name, _)| name.as_str()).collect();
        let slots_given = match slots_of(&names, written(args)) {
            Ok(given) => given,
            Err(d) => {
                // `f("all: {xs.join(", ")}")` is two texts: that the first ends inside its braces is the mistake.
                let texts = args.iter().filter_map(|a| if let AK::Text(t) = &a.value.kind { Some(t) } else { None });
                texts.filter(|t| t.prefix.is_none()).try_for_each(|t| self.pieces(t).map(|_| ()))?;
                return Err(takes(&self.prog, d));
            }
        };
        for (a, idx) in args.iter().zip(slots_given) {
            let ty = asked.get(idx);
            let is_fn = ty.is_some_and(|ty| matches!(&*open(&self.prog, ty).0, Ty::Func(of, _) if of.len() == 1));
            let value = match ty.and_then(|ty| self.core_choice(ty, &a.value)) {
                Some(choice) => choice,
                None if is_fn && self.mentions_it(&a.value) => self.implicit_lambda(cx, &a.value)?,
                None => {
                    let (from, value) = (self.told(), self.lower_arg(cx, &a.value));
                    self.worded(from, value, |lw, e| lw.as_data(cx, &a.value, e))?
                }
            };
            slots.give(idx, value);
        }
        for (slot, (name, has_default)) in slots.iter().zip(sig) {
            if slot.is_none() && !has_default {
                let d = IrError::error("E-TYPE-ARITY", span, format!("missing argument `{name}`"));
                return Err(takes(&self.prog, d));
            }
        }
        Ok(slots)
    }
}

impl Lowerer {
    /// `d` of `xs.any(late)`, with the function of that name as a lambda: `late(it)`, `(a, b) => add(a, b)`.
    fn as_lambda(&self, cx: &Cx, e: &ast::Expr, d: IrError) -> IrError {
        let AK::Name(name) = &e.kind else { return d };
        let Ok(Named::Bind(Binding::Decl(f @ DeclRef::Fn(_)))) = self.resolve(cx, name, e.span) else { return d };
        let takes = match self.prog.ast_of(f).map(|decl| decl.params.iter().flatten().count()) {
            Some(1) => format!("{name}(it)"),
            Some(2) => format!("(a, b) => {name}(a, b)"),
            _ => return d,
        };
        IrError::error(d.code, d.span.unwrap_or(e.span), d.message)
            .with_edit(e.span, takes)
            .with_note("a function is handed over as what is done with each item: `it` is the item")
    }
}

/// Text that may be written over several lines, on one.
pub(crate) fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// An argument as [`slots_of`] reads it.
pub(crate) fn written(args: &[ast::Arg]) -> impl ExactSizeIterator<Item = (Option<&str>, Span)> {
    args.iter().map(|a| (a.name.as_ref().map(|n| n.name.as_str()), a.span))
}

/// Which of the parameters `names` each argument is for: in order, then by name. An argument is its name and where it
/// stands, the name included. A call, a pattern and a member read them alike.
pub fn slots_of<'a>(
    names: &[&str],
    args: impl ExactSizeIterator<Item = (Option<&'a str>, Span)>,
) -> Result<Vec<usize>, IrError> {
    let given = args.len();
    let wrong = |span, text: String| IrError::error("E-TYPE-ARITY", span, text);
    let mut out: Vec<usize> = Vec::new();
    let mut named = false;
    for (name, span) in args {
        let slot = match name {
            None if named => return Err(wrong(span, "a positional argument after a named one".into())),
            None if out.len() == names.len() => {
                return Err(wrong(span, format!("too many arguments: {} expected", names.len())).with_expected(
                    if names.len() == 1 { "1 argument".into() } else { format!("{} arguments", names.len()) },
                    given.to_string(),
                ));
            }
            None => out.len(),
            Some(name) => {
                named = true;
                names.iter().position(|n| *n == name).ok_or_else(|| {
                    let word = Span { hi: span.lo + next_id(name.len()), ..span };
                    let d = wrong(word, format!("no parameter `{name}`"))
                        .with_expected(format!("one of {}", names.join(", ")), name.to_string());
                    let names: Vec<String> = names.iter().map(ToString::to_string).collect();
                    match nearest(name, names.iter()) {
                        Some(meant) => d.with_edit(word, meant),
                        None => d,
                    }
                })?
            }
        };
        if out.contains(&slot) {
            return Err(wrong(span, format!("`{}` is given twice", names[slot])));
        }
        out.push(slot);
    }
    Ok(out)
}
