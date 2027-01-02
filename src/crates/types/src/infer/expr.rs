//! Expressions: one function for each form that has a rule of its own.

use super::Body;
use super::say::Why;
use crate::dim;
use crate::ty::{Type, erase, holds_float};
use crate::{ElseKind, Member};
use spec_lang_diag::Diag;
use spec_lang_ir::num::{Dim, Word};
use spec_lang_ir::{
    Arm, Branch, Callee, CmpOp, DeclRef, DeviceId, Expr, ExprKind as K, Failure, InterpPart, LambdaBody, LambdaId, Lit,
    NONE_TAG, Name, Pattern, Program, SOME_TAG, Scale, Size, Ty, TypeDef, TypeId, UnOp, nearest, relative,
};
use spec_lang_syntax::Span;
use std::collections::BTreeSet;

/// The type a place wants and why. Without one the expression says its own.
pub(super) type Goal<'a, 'p> = Option<(&'a Type, Why<'p>)>;

impl<'p> Body<'_, 'p> {
    /// The type of `e`.
    pub(super) fn synth(&mut self, e: &'p Expr) -> Type {
        let t = self.of(e, None);
        let t = self.read(e, t);
        self.it.set(e, &t);
        t
    }

    /// `e` where a `want` belongs. Gives [`Type::Never`] when `e` never gives a value and [`Type::Error`] when it is
    /// wrong, else `want`.
    pub(super) fn check(&mut self, e: &'p Expr, want: &Type, why: Why<'p>) -> Type {
        let errors = self.it.errors.len();
        let want = self.wants(e, want);
        let found = self.of(e, Some((want, why)));
        let found = self.read(e, found);
        self.it.set(e, &found);
        match found {
            Type::Never => Type::Never,
            Type::Error => Type::Error,
            found if self.unify(&found, want) => found,
            // Something inside is wrong already: what it gives says little.
            _ if self.it.errors.len() > errors => Type::Error,
            found => self.mismatch(e, want, &found, why),
        }
    }

    /// [`Self::check`] for a place that may want nothing.
    pub(super) fn expr(&mut self, e: &'p Expr, goal: Goal<'_, 'p>) -> Type {
        match goal {
            Some((want, why)) => self.check(e, want, why),
            None => self.synth(e),
        }
    }

    /// The type `e` has. A form made of parts that give its value hands `goal` on to them; for any other it says
    /// nothing, and [`Self::check`] compares.
    ///
    /// A text nests 1000 deep and this follows it on whatever stack the caller has, so a form with something to keep
    /// while it reads its parts has a frame of its own, and only that form pays for it: `inline(never)`.
    pub(super) fn of(&mut self, e: &'p Expr, goal: Goal<'_, 'p>) -> Type {
        let p = self.p;
        match &e.kind {
            K::Unit => Type::Unit,
            K::Bool(_) => Type::Bool,
            K::Int(n) => self.whole_literal(*n, e.span),
            K::Text(_) => Type::Text,
            K::Interp(parts) => self.interpolated(parts),
            K::Local(name) => match self.local(name) {
                Some(t) => t.clone(),
                None => self.unsupported(e.span, format!("`{name}`, which has no value here")),
            },
            K::Const(c) => self.it.result(DeclRef::Const(*c), p.constant(*c).ty.as_ref(), &[]),
            K::State(s) => erase(p, &p.state(*s).ty, &[]),
            K::Variant { ty, tag } if *ty == p.option_type && *tag == NONE_TAG => Type::option(self.fresh()),
            K::Variant { ty, .. } => self.any_of(*ty),
            K::Hole { name, ty } => self.hole(name, ty.as_ref(), goal, e.span),
            K::Call { callee: Callee::Variant(ty, tag), args, .. } if *ty == p.option_type && *tag == SOME_TAG => {
                self.some(args, goal)
            }
            K::Call { callee, targs, args } => self.call(e, *callee, targs, args, goal),
            K::CallValue { callee, args } => self.call_value(callee, args, e.span),
            K::Emit { event, args } => self.emit(p.event(*event), args, e.span),
            K::Start { task, args } => {
                self.call(e, Callee::Rule(*task), &[], args, None);
                Type::Unit
            }
            K::Method { recv, name, args } => self.method(e, recv, name, args, goal),
            K::Prop { recv, name } => self.prop(e, recv, name),
            K::Index { recv, key } => self.index(recv, key),
            K::With { recv, fields } => self.with(recv, fields),
            K::EffectRead(op) => match p.effect_op(*op).and_then(|o| o.result.as_ref()) {
                Some(t) => erase(p, t, &[]),
                None => Type::Unit,
            },
            K::Lambda(id) => self.lambda(*id, goal),
            K::Unary(op, x) => self.unary(*op, x, e.span),
            K::Binary(op, l, r) => self.binary(*op, l, r, e.span),
            K::Compare(first, rest) => self.compare(first, rest),
            K::Is { value, pattern, .. } => self.is(value, pattern),
            K::Range { lo, hi, .. } => self.range(lo, hi),
            K::Tuple(items) => self.tuple(items, goal),
            K::List(items) => self.list(items, goal),
            K::SetOf(items) => self.set_of(items, goal, e.span),
            K::MapOf(pairs) => self.map(pairs, goal, e.span),
            K::If { cond, then, els } => self.choice(cond, then, els, goal),
            K::Else { value, fallback } => self.or_else(e, value, fallback, goal),
            K::Fail(f) => {
                self.failure(f);
                Type::Never
            }
            K::Premise(holds) => {
                self.check(holds, &Type::Bool, Why::Logic("implies"));
                Type::Bool
            }
            K::TryCall(call) => {
                let t = self.synth(call);
                Type::Result(Box::new(self.held(t)))
            }
            K::Match { scrutinee, arms } => self.matched(scrutinee, arms, goal),
            K::Block(b) => self.value_block(b, goal),
            K::Liveness { within, pred, .. } => {
                if let Some(d) = within {
                    self.check(d, &Type::Time, Why::Argument { name: "d", of: "within" });
                }
                let of = if within.is_some() { "within" } else { "eventually" };
                let world = Type::World(self.decl.module);
                self.check(pred, &Type::Func(vec![world], Box::new(Type::Bool)), Why::Argument { name: "p", of });
                Type::Bool
            }
            K::All { branches } => self.all(branches),
            K::Race { branches, timeout } => self.race(branches, timeout.as_deref(), goal),
            K::Borrow { place, .. } => self.place(place),
            K::Generic(_) => Type::int(),
            K::Device { device, field, value, .. } => self.register(*device, *field, value.as_deref()),
            K::DeviceWrites(_) => Type::list(Type::Tuple(vec![Type::Text, Type::int()])),
            K::ArrayFill(x) => self.array_fill(x, goal, e.span),
            K::LiveValues { world, ty } => self.live_values(world, *ty),
            // [`crate::settle_owned`] writes them, into a program that is typed.
            K::Take { name, .. } => self.local(name).cloned().unwrap_or(Type::Error),
            K::Mint { value, .. } => self.expr(value, goal),
            K::Around { x, by } => {
                let t = self.number(x, Why::Bound);
                self.spread(&t, x, by)
            }
            K::Old(before) => self.expr(before, goal),
            K::Num(n) => match self.literal(n, e.span) {
                Some(t) => t,
                None => self.unsupported(e.span, e.kind.form()),
            },
            K::Lit(Lit::Bytes(_)) => Type::Bytes,
            K::Lit(Lit::Date(_)) => Type::Date,
            K::Lit(Lit::Url(_)) => Type::Url,
            K::Lit(Lit::Regex(_)) => Type::Regex,
            K::Atomic { .. } => self.unsupported(e.span, e.kind.form()),
        }
    }

    /// `all(f(x), g(y))` gives a tuple, `all(a: f(x), b: g(y))` one whose parts are read by their names.
    fn all(&mut self, branches: &'p [Branch]) -> Type {
        let parts: Vec<Type> = branches.iter().map(|b| self.synth(&b.value)).collect();
        let names: Option<Vec<String>> = branches.iter().map(|b| b.name.clone()).collect();
        names.map_or(Type::Tuple(parts.clone()), |names| Type::Group(names.into_iter().zip(parts).collect()))
    }

    /// `race(f(x), g(y), timeout(5s))`: every branch gives a value of one type.
    fn race(&mut self, branches: &'p [Branch], timeout: Option<&'p Expr>, goal: Goal<'_, 'p>) -> Type {
        if let Some(d) = timeout {
            self.check(d, &Type::Time, Why::Argument { name: "d", of: "timeout" });
        }
        branches.iter().fold(Type::Never, |so_far, b| self.branch(so_far, &b.value, goal))
    }

    /// One more part that gives the value of a form: `goal`, or what the parts before it gave.
    #[inline(never)]
    pub(super) fn branch(&mut self, so_far: Type, e: &'p Expr, goal: Goal<'_, 'p>) -> Type {
        let t = match goal {
            Some((want, why)) => self.check(e, want, why),
            None if so_far == Type::Never => self.synth(e),
            None => self.check(e, &so_far, Why::Branch),
        };
        if matches!(so_far, Type::Never | Type::Error) { t } else { so_far }
    }

    #[inline(never)]
    fn interpolated(&mut self, parts: &'p [InterpPart]) -> Type {
        for part in parts {
            if let InterpPart::Expr(x) = part {
                let t = self.synth(x);
                if self.it.solver.known(&t).holds_function() {
                    self.wrong(Diag::error("E-TYPE-MISMATCH", x.span, "a function has no text"));
                }
            }
        }
        Type::Text
    }

    /// `?name`: any value, of the type its place wants or the one written behind it.
    #[inline(never)]
    fn hole(&mut self, name: &str, ty: Option<&'p Ty>, goal: Goal<'_, 'p>, span: Span) -> Type {
        // It is told already what is wrong here.
        if name.is_empty() {
            return Type::Error;
        }
        if let Some(ty) = ty {
            self.written(ty);
            return erase(self.p, ty, &[]);
        }
        match goal {
            Some((want, _)) => want.clone(),
            None => self.wrong(
                Diag::error("E-HOLE-TYPE", span, format!("nothing here says what `?{name}` is"))
                    .with_note("write its type where it is used: `let x: Int = ?x;`"),
            ),
        }
    }

    /// The data of a failure. A declared error has the fields of its type; one that declares itself takes any.
    #[inline(never)]
    pub(super) fn failure(&mut self, f: &'p Failure) {
        match f.error.ty {
            Some(ty) => {
                self.data(ty, &f.args, f.error.span);
            }
            None => f.args.iter().flatten().for_each(|x| {
                let t = self.synth(x);
                if self.it.solver.known(&t).holds_function() {
                    let what = "a function is no data: it is an argument or the result of a `fn`";
                    self.wrong(Diag::error("E-TYPE-MISMATCH", x.span, what));
                }
            }),
        }
    }

    #[inline(never)]
    fn choice(&mut self, cond: &'p Expr, then: &'p Expr, els: &'p Expr, goal: Goal<'_, 'p>) -> Type {
        let t = self.scope(|b| {
            b.check(cond, &Type::Bool, Why::Truth("a condition"));
            b.branch(Type::Never, then, goal)
        });
        self.branch(t, els, goal)
    }

    // ---- collections ----

    #[inline(never)]
    fn range(&mut self, lo: &'p Expr, hi: &'p Expr) -> Type {
        let t = self.number(lo, Why::Bound);
        let above = self.beside(hi, &t, Why::Bound);
        let (t, above) = (self.known(&t), self.known(&above));
        Type::RangeOf(Box::new(dim::sum(&t, &above).unwrap_or(t)))
    }

    #[inline(never)]
    fn list(&mut self, items: &'p [Expr], goal: Goal<'_, 'p>) -> Type {
        let (wanted, size) = match goal.map(|(want, _)| self.it.solver.so_far(want)) {
            Some(Type::List(t)) => (Some(*t), None),
            // Where an array belongs, as many items as it has are one. An error in its size is said where the size is.
            Some(Type::Array(t, n)) if *n == Type::Size(Size::Is(items.len() as i128)) || *n == Type::Error => {
                (Some(*t), Some(n))
            }
            _ => (None, None),
        };
        let item = self.items(items, wanted);
        match size {
            Some(n) => Type::Array(Box::new(item), n),
            None => Type::list(item),
        }
    }

    /// `Uart.data.read()` gives what the register holds, `Uart.data.write(x)` takes it.
    #[inline(never)]
    fn register(&mut self, device: DeviceId, field: u32, value: Option<&'p Expr>) -> Type {
        let p = self.p;
        let TypeDef::Record(fields) = &p.ty(p.device(device).ty).def else { return Type::Error };
        let Some(f) = fields.get(field as usize) else { return Type::Error };
        let t = erase(p, &f.ty, &[]);
        match value {
            Some(x) => {
                self.check(x, &t, Why::Argument { name: "x", of: "write" });
                Type::Unit
            }
            None => t,
        }
    }

    /// `Array(fill: x)`: its place says how many.
    #[inline(never)]
    fn array_fill(&mut self, x: &'p Expr, goal: Goal<'_, 'p>, span: Span) -> Type {
        match goal.map(|(want, _)| self.it.solver.so_far(want)) {
            Some(Type::Array(item, n)) => {
                self.check(x, &item, Why::Item);
                Type::Array(item, n)
            }
            _ => {
                self.synth(x);
                let d = Diag::error("E-TYPE-AMBIG", span, "how many items the array has is not known here");
                self.wrong(d.with_note("write the type where it goes: `let a: Array[u8, 4] = Array(fill: 0);`"))
            }
        }
    }

    #[inline(never)]
    fn set_of(&mut self, items: &'p [Expr], goal: Goal<'_, 'p>, span: Span) -> Type {
        let wanted = goal.and_then(|(want, _)| match self.it.solver.shallow(want) {
            Type::Set(t) => Some((**t).clone()),
            _ => None,
        });
        let item = self.items(items, wanted);
        self.keyed(&item, span);
        Type::Set(Box::new(item))
    }

    #[inline(never)]
    fn some(&mut self, args: &'p [Option<Expr>], goal: Goal<'_, 'p>) -> Type {
        let wanted = goal.and_then(|(want, _)| match self.it.solver.shallow(want) {
            Type::Option(t) => Some((**t).clone()),
            _ => None,
        });
        let inside = match args {
            [Some(x)] => match wanted {
                Some(want) => {
                    self.check(x, &want, Why::Argument { name: "value", of: "Some" });
                    want
                }
                None => self.synth(x),
            },
            _ => Type::Error,
        };
        Type::option(self.held(inside))
    }

    #[inline(never)]
    fn tuple(&mut self, items: &'p [Expr], goal: Goal<'_, 'p>) -> Type {
        if let Some((want, why)) = goal
            && let Type::Tuple(ts) = self.known(want)
            && ts.len() == items.len()
        {
            for (x, t) in items.iter().zip(&ts) {
                self.check(x, t, why);
            }
            return Type::Tuple(ts);
        }
        let mut ts = Vec::with_capacity(items.len());
        for x in items {
            let t = self.synth(x);
            ts.push(self.held(t));
        }
        Type::Tuple(ts)
    }

    /// The type of the items of a collection.
    fn items(&mut self, items: &'p [Expr], wanted: Option<Type>) -> Type {
        let said = wanted.is_some();
        let mut item = wanted.unwrap_or_else(|| self.fresh());
        for x in items {
            // Which of two that differ is the wrong one nobody knows: it is said once.
            if self.check(x, &item, Why::Item) == Type::Error && !said {
                item = Type::Error;
            }
        }
        item
    }

    #[inline(never)]
    fn map(&mut self, pairs: &'p [(Expr, Expr)], goal: Goal<'_, 'p>, span: Span) -> Type {
        let (mut k, mut v, said) = match goal.map(|(want, _)| self.known(want)) {
            Some(Type::Map(k, v)) => (*k, *v, true),
            _ => (self.fresh(), self.fresh(), false),
        };
        let mut given = BTreeSet::new();
        for (key, value) in pairs {
            for (x, t) in [(key, &mut k), (value, &mut v)] {
                if self.check(x, t, Why::Item) == Type::Error && !said {
                    *t = Type::Error;
                }
            }
            if Constant::of(key).is_some_and(|c| !given.insert(c)) {
                let text = format!("the key `{}` is given twice", self.p.snippet(key.span));
                self.wrong(Diag::error("E-TYPE-ARITY", key.span, text));
            }
        }
        self.keyed(&k, span);
        Type::Map(Box::new(k), Box::new(v))
    }

    /// A key of a Map or an item of a Set: found again by `==`, so nothing that rounds.
    pub(super) fn keyed(&mut self, t: &Type, span: Span) {
        self.ordered(t, span, "the keys of a Map and the items of a Set");
        if holds_float(self.p, &self.it.solver.known(t), &mut BTreeSet::new()) {
            let d = Diag::error("E-TYPE-MISMATCH", span, "a Float is no key of a Map and no item of a Set");
            self.wrong(
                d.with_note("two ways to compute one number can end a rounding apart: key by an Int or a Decimal"),
            );
        }
    }

    pub(super) fn ordered(&mut self, t: &Type, span: Span, what: &str) {
        if self.it.solver.known(t).holds_function() {
            self.wrong(Diag::error("E-TYPE-MISMATCH", span, format!("{what} have an order, and a function has none")));
        }
    }

    #[inline(never)]
    fn index(&mut self, recv: &'p Expr, key: &'p Expr) -> Type {
        let t = self.before(recv);
        let t = self.known(&t);
        match self.only_state(recv, t) {
            Type::Map(k, v) => {
                self.check(key, &k, Why::Key);
                *v
            }
            Type::List(item) | Type::Array(item, _) => {
                self.count(key, Why::Position);
                *item
            }
            Type::Bytes => {
                self.count(key, Why::Position);
                Type::Word(Word::U8)
            }
            other => {
                self.synth(key);
                self.no_index(recv, &other)
            }
        }
    }

    /// `other` is no Map and no List.
    #[inline(never)]
    pub(super) fn no_index(&mut self, recv: &'p Expr, other: &Type) -> Type {
        match other {
            Type::Never | Type::Error => other.clone(),
            Type::Var(_) => self.ambiguous(recv.span, "an index"),
            _ => {
                self.blame(recv);
                let mut d = Diag::error("E-TYPE-MISMATCH", recv.span, format!("{} has no index", self.text(other)))
                    .with_expected("a Map, a List or Bytes", self.text(other));
                if *other == Type::Text {
                    d = d.with_note("the first letters are `t.take(n)`, the rest `t.drop(n)`");
                }
                if let Type::Tuple(_) = other {
                    d = d.with_note("a `match` takes it apart: `match p { (a, b) => a; }`");
                }
                if let Type::World(_) = other {
                    d = d.with_note("a world stands for a state where its module has one: name the state you mean");
                }
                self.wrong(d)
            }
        }
    }

    /// `recv.with(f: v, ..)`.
    #[inline(never)]
    fn with(&mut self, recv: &'p Expr, changes: &'p [(Name, Expr)]) -> Type {
        let t = self.synth(recv);
        let t = self.known(&t);
        let p = self.p;
        let (of, fields, args) = match &t {
            Type::Named(ty, args) => match &p.ty(*ty).def {
                TypeDef::Record(fields) => (p.ty(*ty).info.name.as_str(), fields.as_slice(), args.as_slice()),
                _ => ("", &[][..], &[][..]),
            },
            _ => ("", &[][..], &[][..]),
        };
        if of.is_empty() {
            changes.iter().for_each(|(_, x)| {
                self.synth(x);
            });
            return match t {
                Type::Never | Type::Error => t,
                Type::Var(_) => self.ambiguous(recv.span, "`.with(..)`"),
                other => {
                    let text = self.text(&other);
                    self.blame(recv);
                    let d =
                        Diag::error("E-TYPE-MISMATCH", recv.span, "`.with` copies a record with some fields changed");
                    self.wrong(d.with_expected("a record", text))
                }
            };
        }
        let mut given = BTreeSet::new();
        for (name, x) in changes {
            let word = self.name_before(x.span, name);
            if !given.insert(name) {
                self.wrong(Diag::error("E-TYPE-ARITY", word, format!("`{name}` is given twice")));
            }
            match fields.iter().find(|f| f.name == *name) {
                Some(f) => {
                    self.check(x, &erase(p, &f.ty, args), Why::Field { name, of });
                    self.fits(x, &f.ty);
                }
                None => {
                    self.synth(x);
                    let mut d = Diag::error("E-TYPE-ARITY", word, format!("{of} has no field `{name}`"));
                    if let Some(n) = nearest(name, fields.iter().map(|f| &f.name)) {
                        d = d.with_edit(word, n.clone()).with_note(format!("did you mean `{n}`?"));
                    }
                    self.wrong(d);
                }
            }
        }
        t
    }

    /// The word `name` of `name: value`, by where the value stands.
    fn name_before(&self, value: Span, name: &str) -> Span {
        let before = self.p.snippet(Span { lo: 0, hi: value.lo, ..value });
        let text = before.trim_end().strip_suffix(':').map(str::trim_end).filter(|t| t.ends_with(name));
        text.map_or(value, |text| {
            let hi = u32::try_from(text.len()).unwrap_or(value.lo);
            Span { lo: hi - u32::try_from(name.len()).unwrap_or(0), hi, ..value }
        })
    }

    // ---- functions ----

    #[inline(never)]
    fn lambda(&mut self, id: LambdaId, goal: Goal<'_, 'p>) -> Type {
        let lambda = self.p.lambda(id);
        let wanted = match goal.map(|(want, _)| self.known(want)) {
            Some(Type::Func(params, result)) => {
                if params.len() != lambda.params.len() {
                    let (takes, given) = (lambda.params.len(), params.len());
                    let text = format!("the function here is given {given} argument(s), and this one takes {takes}");
                    // The head alone: a mistake in the body is another one, and both are told.
                    let d = Diag::error("E-TYPE-ARITY", lambda.head, text)
                        .with_expected(format!("{given} parameter(s)"), takes.to_string());
                    let whole = if let [one] = params.as_slice() { self.taken_apart(one, takes) } else { None };
                    return self.wrong(match whole {
                        Some((of, what)) => {
                            let names = self.p.snippet(lambda.head);
                            d.with_edit(lambda.head, format!("{of}{names}{}", if of == "(" { ")" } else { "" }))
                                .with_note(format!("the one argument is {what}: a pattern takes it apart"))
                        }
                        None => d,
                    });
                }
                Some((params, *result))
            }
            _ => None,
        };
        let (params, result) = match wanted {
            Some((params, result)) => (params, Some(result)),
            None => (lambda.params.iter().map(|_| self.fresh()).collect(), None),
        };
        self.lambda_of(id, params, result)
    }

    /// The lambda `id` whose parameters are of the types `params`, and which gives a `result` where one is wanted.
    fn lambda_of(&mut self, id: LambdaId, params: Vec<Type>, result: Option<Type>) -> Type {
        let lambda = self.p.lambda(id);
        let given = self.scope(|b| {
            for (name, t) in lambda.params.iter().zip(&params) {
                b.bind(name, t.clone());
            }
            let goal = result.as_ref().map(|t| (t, Why::Result));
            match &lambda.body {
                LambdaBody::Expr(x) => b.expr(x, goal),
                LambdaBody::Block(x) => b.value_block(x, goal),
            }
        });
        let result = result.unwrap_or_else(|| self.held(given));
        Type::func(params, result)
    }

    /// What to write before `n` names in brackets so that they are the parts of one value of type `t`, and what that is.
    fn taken_apart(&mut self, t: &Type, n: usize) -> Option<(String, &'static str)> {
        match self.known(t) {
            Type::Tuple(items) if items.len() == n => Some(("(".into(), "a tuple")),
            Type::Named(ty, _) => {
                let decl = self.p.ty(ty);
                let TypeDef::Record(fields) = &decl.def else { return None };
                let is_here = decl.info.module == self.decl.module || self.p.is_core(&decl.info);
                (is_here && fields.len() == n).then(|| (decl.info.name.clone(), "a record"))
            }
            _ => None,
        }
    }

    #[inline(never)]
    fn call_value(&mut self, callee: &'p Expr, args: &'p [Expr], span: Span) -> Type {
        // Of a lambda that is called where it stands, the arguments say what it takes.
        if let K::Lambda(id) = callee.kind
            && self.p.lambda(id).params.len() == args.len()
        {
            let params = args.iter().map(|x| self.synth(x)).collect::<Vec<_>>();
            let params = params.into_iter().map(|t| self.held(t)).collect();
            let f = self.lambda_of(id, params, None);
            self.it.set(callee, &f);
            return if let Type::Func(_, result) = f { *result } else { f };
        }
        let f = self.synth(callee);
        match self.known(&f) {
            Type::Func(params, result) if params.len() == args.len() => {
                let of = self.p.snippet(callee.span);
                for (x, t) in args.iter().zip(&params) {
                    self.check(x, t, Why::Argument { name: "it", of });
                }
                *result
            }
            Type::Func(params, _) => {
                let text = format!("the function takes {} argument(s)", params.len());
                self.wrong(
                    Diag::error("E-TYPE-ARITY", span, text)
                        .with_expected(params.len().to_string(), args.len().to_string()),
                )
            }
            Type::Var(_) => {
                let params = args.iter().map(|x| self.synth(x)).collect::<Vec<_>>();
                let params = params.into_iter().map(|t| self.held(t)).collect();
                let result = self.fresh();
                self.unify(&f, &Type::func(params, result.clone()));
                result
            }
            Type::Never | Type::Error => {
                args.iter().for_each(|x| {
                    self.synth(x);
                });
                self.known(&f)
            }
            other => {
                let text = self.text(&other);
                let d = match &callee.kind {
                    K::Local(name) if self.p.has_free(name) => {
                        let what = format!("`{name}` is a local here, so this body cannot call the free `{name}`");
                        Diag::error("E-NAME-SHADOW", callee.span, what).with_note("rename the local")
                    }
                    _ => Diag::error("E-TYPE-MISMATCH", callee.span, "only a function is called"),
                };
                self.wrong(d.with_expected("a function", text))
            }
        }
    }

    // ---- operators ----

    #[inline(never)]
    fn unary(&mut self, op: UnOp, x: &'p Expr, span: Span) -> Type {
        match op {
            UnOp::Not => {
                self.check(x, &Type::Bool, Why::Logic("not"));
                Type::Bool
            }
            UnOp::Neg | UnOp::Pos => self.signed(op, x),
            UnOp::Own | UnOp::Ref | UnOp::Mut => self.unsupported(span, "`own`, `ref` and `mut` (machine altitude)"),
        }
    }

    #[inline(never)]
    fn compare(&mut self, first: &'p Expr, rest: &'p [(CmpOp, Expr)]) -> Type {
        // `none == x`: of two sides that differ it is the literal that is wrong.
        if let [(CmpOp::Eq | CmpOp::Ne, second)] = rest
            && is_literal(first)
            && !is_literal(second)
        {
            let t = self.synth(second);
            let t = self.held(t);
            if self.check(first, &t, Why::Compared) == Type::Error {
                self.blame(second);
            }
            self.comparable(&t, second.span);
            return Type::Bool;
        }
        let mut left = first;
        // Until the first link it may still be asked what it is.
        let mut known = None;
        for (op, right) in rest {
            let t = match (op, known) {
                (CmpOp::In, known) => self.contained(left, known, right),
                (_, Some(t)) => self.linked(*op, left, t, right),
                (_, None) => {
                    let t = self.synth(left);
                    self.linked(*op, left, t, right)
                }
            };
            known = Some(t);
            left = right;
        }
        Type::Bool
    }

    /// `left op right`, `left` being a `t`: gives the type of `right`.
    fn linked(&mut self, op: CmpOp, left: &'p Expr, t: Type, right: &'p Expr) -> Type {
        let t = self.held(t);
        let next = self.beside(right, &t, Why::Compared);
        if next == Type::Error {
            self.blame(left);
            return Type::Error;
        }
        if matches!(op, CmpOp::Eq | CmpOp::Ne) {
            self.comparable(&t, left.span);
            return next;
        }
        if self.it.solver.is_open_number(&t) {
            return next;
        }
        match self.known(&t) {
            Type::Int(_)
            | Type::Word(_)
            | Type::Decimal(..)
            | Type::Float(_)
            | Type::Time
            | Type::Date
            | Type::Text
            | Type::Bytes
            | Type::Error => next,
            Type::Var(_) => self.ambiguous(left.span, "`<`"),
            other => {
                let text = self.text(&other);
                self.wrong(
                    Diag::error("E-TYPE-MISMATCH", left.span, "`<` compares numbers, dates, Text and Bytes")
                        .with_expected("a number, a Date or a Text", text)
                        .with_note("`sort`, `min` and `max` put values of any type in order"),
                )
            }
        }
    }

    /// Whoever compares a `t` with another one by `==`, `in`, a row of a table or a step asks for this.
    pub(super) fn comparable(&mut self, t: &Type, span: Span) {
        if self.it.solver.known(t).holds_function() {
            self.wrong(Diag::error("E-TYPE-MISMATCH", span, "a function equals nothing, not even itself"));
        }
    }

    /// `left in lo..=hi`: as `lo <= left` and `left <= hi`, so a number without a suffix is what `left` is.
    #[inline(never)]
    fn between(&mut self, left: &'p Expr, known: Option<Type>, lo: &'p Expr, hi: &'p Expr, range: &'p Expr) -> Type {
        let t = known.unwrap_or_else(|| self.synth(left));
        let t = self.held(t);
        for bound in [lo, hi] {
            if self.beside(bound, &t, Why::Bound) == Type::Error {
                self.blame(left);
            }
        }
        let t = Type::RangeOf(Box::new(self.known(&t)));
        self.it.set(range, &t);
        t
    }

    /// `left in x ± by`: the same of `x`, and of `by` where it is no share.
    #[inline(never)]
    fn near(&mut self, left: &'p Expr, known: Option<Type>, x: &'p Expr, by: &'p Expr, range: &'p Expr) -> Type {
        let t = known.unwrap_or_else(|| self.synth(left));
        let t = self.held(t);
        if self.beside(x, &t, Why::Bound) == Type::Error {
            self.blame(left);
        }
        let t = self.spread(&t, x, by);
        self.it.set(range, &t);
        t
    }

    /// `x ± by` around an `x` that is a `t`.
    fn spread(&mut self, t: &Type, x: &'p Expr, by: &'p Expr) -> Type {
        let t = self.known(t);
        if !relative(x, by) {
            let by = self.beside(by, &t, Why::Bound);
            let by = self.known(&by);
            return Type::RangeOf(Box::new(dim::sum(&t, &by).unwrap_or(t)));
        }
        let share = self.synth(by);
        let ends = match &t {
            Type::Float(_) => {
                self.unify(&share, &Type::Float(Dim::NONE));
                t
            }
            Type::Decimal(_, unit) => Type::Decimal(Scale::Exact, unit.clone()),
            Type::Error => t,
            other => {
                let d =
                    Diag::error("E-TYPE-MISMATCH", by.span, "a share of this is no whole one: write how far it goes");
                return self.wrong(d.with_expected(self.text(other), "a percent"));
            }
        };
        Type::RangeOf(Box::new(ends))
    }

    /// `left in right`: gives the type of `right`.
    fn contained(&mut self, left: &'p Expr, known: Option<Type>, right: &'p Expr) -> Type {
        match &right.kind {
            K::Range { lo, hi, .. } => return self.between(left, known, lo, hi, right),
            K::Around { x, by } => return self.near(left, known, x, by, right),
            _ => {}
        }
        let t = self.synth(right);
        let item = match self.known(&t) {
            Type::List(item) | Type::Set(item) | Type::Map(item, _) | Type::RangeOf(item) => *item,
            Type::Text => Type::Text,
            Type::Var(_) => {
                self.synth(left);
                return self.ambiguous(right.span, "`in`");
            }
            Type::Never | Type::Error => {
                self.synth(left);
                return t;
            }
            other => {
                self.synth(left);
                let text = self.text(&other);
                return self.wrong(
                    Diag::error("E-TYPE-MISMATCH", right.span, "`in` looks into a collection, a range or a Text")
                        .with_expected("a List, a Set, a Map, a range or a Text", text),
                );
            }
        };
        match known {
            // The middle of a chain: its type is known already.
            Some(found) => {
                if !self.unify(&found, &item) {
                    self.mismatch(left, &item, &found, Why::Member);
                }
            }
            None => {
                if self.check(left, &item, Why::Member) == Type::Error {
                    self.blame(right);
                }
            }
        }
        self.comparable(&item, left.span);
        t
    }

    #[inline(never)]
    /// The names it binds are locals from here on: whoever it decides for ends them.
    fn is(&mut self, value: &'p Expr, pattern: &'p Pattern) -> Type {
        let t = self.synth(value);
        self.pattern(pattern, &t);
        Type::Bool
    }

    // ---- choices ----

    /// `value else fallback`. An item of a collection is a value as it stands there, so a `none` among them is none that
    /// the fallback is for; any other `none` is.
    #[inline(never)]
    fn or_else(&mut self, e: &'p Expr, value: &'p Expr, fallback: &'p Expr, goal: Goal<'_, 'p>) -> Type {
        let whole = self.synth(value);
        let unwrap = !self.is_item(value);
        let whole = self.known(&whole);
        let inside = match &whole {
            Type::Never => return self.expr(fallback, goal),
            Type::Error => {
                self.synth(fallback);
                return Type::Error;
            }
            // The least of `[]`: what it would be, the fallback says.
            Type::Var(_) if unwrap => {
                let other = self.synth(fallback);
                if matches!(self.known(&other), Type::Option(_) | Type::Var(_)) {
                    return self.ambiguous(value.span, "`else`");
                }
                self.unify(&other, &whole);
                self.set_else(e.id, ElseKind::Handle);
                return self.of_goal(value, &whole, goal);
            }
            Type::Option(t) if unwrap => Some((**t).clone()),
            _ => None,
        };
        let Some(inside) = inside else {
            self.set_else(e.id, ElseKind::Handle);
            return self.or_fallback(value, &whole, fallback, goal);
        };
        if is_literal(fallback) && !matches!(self.known(&inside), Type::Var(_)) && !is_option(self.p, fallback) {
            self.set_else(e.id, ElseKind::Unwrap);
            return self.or_fallback(value, &inside, fallback, goal);
        }
        let other = self.synth(fallback);
        if other == Type::Error {
            // Which `else` it is, the type of the fallback says.
            return Type::Error;
        }
        let one = other == Type::Never || self.unify(&other, &inside);
        if !one && self.unify(&other, &whole) {
            // With `none` for a failure there is one reading: a `none` before it is that already.
            let kind = if is_none(self.p, fallback) { ElseKind::Handle } else { ElseKind::FirstSome };
            self.set_else(e.id, kind);
            return self.of_goal(value, &whole, goal);
        }
        self.set_else(e.id, ElseKind::Unwrap);
        let given = self.of_goal(value, &inside, goal);
        if one || given == Type::Error {
            return given;
        }
        self.blame(value);
        self.mismatch(fallback, &inside, &other, Why::Fallback)
    }

    /// Whether `e` gives an item of a collection, or fails for want of one: `m[k]`, `xs.first`, `xs.min()`.
    fn is_item(&self, e: &Expr) -> bool {
        let (K::Prop { name, .. } | K::Method { name, .. }) = &e.kind else { return matches!(e.kind, K::Index { .. }) };
        let Some(Member::Core(head)) = self.it.typed.member(e) else { return false };
        self.p.core.members.get(*head, name).is_some_and(|sig| sig.fails.iter().any(|f| f == "Missing"))
    }

    /// `value`, which gives a `t`, or `fallback`.
    fn or_fallback(&mut self, value: &'p Expr, t: &Type, fallback: &'p Expr, goal: Goal<'_, 'p>) -> Type {
        let given = self.of_goal(value, t, goal);
        if given == Type::Error {
            self.synth(fallback);
            return given;
        }
        match self.check(fallback, t, Why::Fallback) {
            Type::Error => {
                self.blame(value);
                Type::Error
            }
            _ => given,
        }
    }

    /// `t`, which `value` gives, where a goal may want another: the mistake is in `value`.
    fn of_goal(&mut self, value: &'p Expr, t: &Type, goal: Goal<'_, 'p>) -> Type {
        match goal {
            Some((want, why)) if !self.unify(t, want) => {
                self.blame(value);
                let d = self.not_of(value.span, want, t, why);
                self.wrong(d)
            }
            _ => t.clone(),
        }
    }

    #[inline(never)]
    fn matched(&mut self, scrutinee: &'p Expr, arms: &'p [Arm], goal: Goal<'_, 'p>) -> Type {
        let value = self.scrutinee(scrutinee, arms.iter().map(|a| &a.pattern));
        let mut sound = value != Type::Error;
        let mut t = Type::Never;
        // A hole is of the type that the other arms have, also where it stands before them.
        let (holes, others): (Vec<_>, Vec<_>) =
            arms.iter().partition(|arm| matches!(arm.value.kind, K::Hole { ty: None, .. }));
        for arm in others.into_iter().chain(holes) {
            t = self.part(super::Part::Arm(arm.of), |b| {
                b.scope(|b| {
                    sound &= b.is_sound(|b| b.pattern(&arm.pattern, &value));
                    b.branch(t, &arm.value, goal)
                })
            });
        }
        if sound {
            self.ask_arms(scrutinee, arms.iter().map(|a| (&a.pattern, a.span)).collect());
        }
        t
    }
}

/// `none`, `Some(x)`.
fn is_option(p: &Program, e: &Expr) -> bool {
    is_none(p, e) || matches!(&e.kind, K::Call { callee: Callee::Variant(ty, _), .. } if *ty == p.option_type)
}

fn is_none(p: &Program, e: &Expr) -> bool {
    matches!(&e.kind, K::Variant { ty, .. } if *ty == p.option_type)
}

/// A literal that can be told from another by its text.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Constant<'p> {
    Bool(bool),
    Int(i128),
    Text(&'p str),
    Variant(TypeId, u32),
}

impl<'p> Constant<'p> {
    fn of(e: &'p Expr) -> Option<Constant<'p>> {
        match &e.kind {
            K::Bool(b) => Some(Constant::Bool(*b)),
            K::Int(n) => Some(Constant::Int(*n)),
            K::Text(t) => Some(Constant::Text(t)),
            K::Variant { ty, tag } => Some(Constant::Variant(*ty, *tag)),
            _ => None,
        }
    }
}

/// A form without a type of its own: it takes that of what it stands beside.
fn is_literal(e: &Expr) -> bool {
    match &e.kind {
        K::Unit
        | K::Bool(_)
        | K::Int(_)
        | K::Num(_)
        | K::Text(_)
        | K::Lit(_)
        | K::Variant { .. }
        | K::Hole { .. }
        | K::Tuple(_)
        | K::List(_)
        | K::SetOf(_)
        | K::MapOf(_) => true,
        K::Unary(UnOp::Neg | UnOp::Pos, x) => is_literal(x),
        K::Call { callee: Callee::Variant(..), .. } => true,
        _ => false,
    }
}
