//! What stands after a dot: a field, a part of a trace, or a member of a built-in type, whose types are those of its
//! row in `libs/core/members.slg`.

use super::Body;
use super::expr::Goal;
use super::say::{Why, in_text, receiver};
use crate::Member;
use crate::dim;
use crate::offer::members_of;
use crate::ty::{Type, TypeArg, erase};
use spec_lang_diag::{Diag, Edit, member_elsewhere};
use spec_lang_ir::num::Dim;
use spec_lang_ir::{
    Arg, Bound, CoreHead, CoreSig, Expr, ExprKind, LambdaBody, ModuleId, OpKind, Param, RuleId, Scale, StateId, Ty,
    TypeDef, TypeId, nearest, slots_of,
};
use spec_lang_syntax::Span;

/// What other languages take the value out of an Option with.
const OUT_OF_AN_OPTION: &[&str] =
    &["unwrap", "unwrap_or", "expect", "get", "value", "or", "orElse", "getOrElse", "or_else"];

impl<'p> Body<'_, 'p> {
    /// `recv.name`.
    #[inline(never)]
    pub(super) fn prop(&mut self, e: &'p Expr, recv: &'p Expr, name: &'p str) -> Type {
        let t = self.before(recv);
        let t = self.known(&t);
        let t = match t {
            Type::World(m) if self.states_named(m, name).is_empty() => {
                if name == "at" {
                    return self.time_of(e, m);
                }
                self.only_state(recv, t)
            }
            // An atomic place has no field: what it holds has.
            Type::Atomic(_) => self.read(recv, t),
            t => t,
        };
        let found = match &t {
            Type::Never | Type::Error => return t,
            Type::Var(_) => return self.ambiguous(recv.span, format!("`.{name}`")),
            Type::Named(ty, args) => self.field(*ty, args, name, e.span),
            Type::World(m) => match self.states_named(*m, name)[..] {
                [s] => Some((Member::WorldState(s), erase(self.p, &self.p.state(s).ty, &[]))),
                [] => None,
                [first, ..] => {
                    let what = format!("several modules of this trace have a state `{name}`");
                    let module = &self.p.modules[self.p.state(first).info.module.index()].name;
                    let d = Diag::error("E-NAME-AMBIG", e.span, what);
                    let note = format!("a law of `{module}` reads its own by this name: write it there, or rename one");
                    return self.wrong(d.with_note(note));
                }
            },
            Type::Event(rules) => self.event_argument(rules, name, e.span),
            Type::Step(rules) => match name {
                "event" => Some((Member::Trace, Type::Event(rules.clone()))),
                "reply" => Some((Member::Trace, Type::Reply(rules.clone()))),
                "before" | "after" => Some((Member::Trace, Type::World(self.decl.module))),
                "at" => Some((Member::Trace, Type::Time)),
                _ => None,
            },
            Type::Trace(rules) => match name {
                "steps" => Some((Member::Trace, Type::list(Type::Step(rules.clone())))),
                "states" => Some((Member::Trace, Type::list(Type::World(self.decl.module)))),
                _ => None,
            },
            Type::Group(parts) => {
                let at = parts.iter().position(|(n, _)| n == name);
                at.map(|i| (Member::GroupItem(index(i)), parts[i].1.clone()))
            }
            _ => self.core_prop(e, recv, &t, name),
        };
        match found {
            Some((_, Type::Error)) => Type::Error,
            Some((member, t)) => {
                self.set_member(e, member);
                t
            }
            None if self.member_of(&t, name).is_some() => {
                let call = Span { lo: recv.span.hi, ..e.span };
                self.wrong(
                    Diag::error("E-TYPE-MISMATCH", call, format!("`{name}` is called: `x.{name}(..)`"))
                        .with_edit(call, format!(".{name}()")),
                )
            }
            None => self.no_member(e, recv, &t, name),
        }
    }

    /// A field of a record, or one that a variant of a sum has.
    fn field(&mut self, ty: TypeId, args: &[TypeArg], name: &str, span: Span) -> Option<(Member, Type)> {
        let p = self.p;
        match &p.ty(ty).def {
            TypeDef::Record(fields) => {
                let i = fields.iter().position(|f| f.name == name)?;
                Some((Member::Field { ty, index: index(i) }, erase(p, &fields[i].ty, args)))
            }
            TypeDef::Sum(variants) => {
                let by_tag: Vec<Option<usize>> =
                    variants.iter().map(|v| v.fields.iter().position(|f| f.name == name)).collect();
                let types = variants.iter().zip(&by_tag).filter_map(|(v, i)| Some(erase(p, &v.fields[(*i)?].ty, args)));
                let t = self.of_one_type(types.collect(), name, span)?;
                Some((Member::VariantField { ty, by_tag: by_tag.into_iter().map(|i| i.map(index)).collect() }, t))
            }
            TypeDef::Alias(_) | TypeDef::Rules(_) => None,
        }
    }

    /// `s.event.no`: the argument of that name, whichever of the rules was called.
    fn event_argument(&mut self, rules: &[RuleId], name: &str, span: Span) -> Option<(Member, Type)> {
        let p = self.p;
        let place = |r: &RuleId| (*r, p.rule(*r).params.iter().position(|x| x.name == name));
        let by_rule: Vec<(RuleId, Option<usize>)> = rules.iter().map(place).collect();
        let types = by_rule.iter().filter_map(|(r, i)| Some(erase(p, &p.rule(*r).params[(*i)?].ty, &[])));
        let t = self.of_one_type(types.collect(), name, span)?;
        Some((Member::EventArg { by_rule: by_rule.into_iter().map(|(r, i)| (r, i.map(index))).collect() }, t))
    }

    /// The type all of `types` are, `None` when there are none.
    fn of_one_type(&mut self, types: Vec<Type>, name: &str, span: Span) -> Option<Type> {
        let mut types = types.into_iter();
        let first = types.next()?;
        match types.find(|t| !self.unify(&first, t)) {
            None => Some(first),
            Some(other) => {
                let d =
                    Diag::error("E-TYPE-MISMATCH", span, format!("`{name}` is of one type here and of another there"))
                        .with_expected(self.text(&first), self.text(&other))
                        .with_note("a `match` says which it is");
                Some(self.wrong(d))
            }
        }
    }

    /// The states `name` may be in a world seen from module `m`: that of `m`, else those of the program.
    fn states_named(&self, m: ModuleId, name: &str) -> Vec<StateId> {
        let all = self.it.states.get(name).map_or(&[][..], Vec::as_slice);
        match all.iter().find(|s| self.p.state(**s).info.module == m) {
            Some(own) => vec![*own],
            None => all.to_vec(),
        }
    }

    /// `w.at` of a world of the module `m`, which has no state `at`: when it began. Where the world stands for its one
    /// state and that has an `at` too, nothing says which is meant.
    fn time_of(&mut self, e: &'p Expr, m: ModuleId) -> Type {
        if let Some(s) = self.p.only_state(m).map(|s| self.p.state(s)) {
            let own = members_of(self.p, &erase(self.p, &s.ty, &[]));
            if own.iter().any(|x| x.name == "at") {
                let what = format!("`at` is the time of this state of the trace, and a field of `{}`", s.info.name);
                let d = Diag::error("E-NAME-AMBIG", e.span, what);
                return self.wrong(d.with_note(format!("the field is `w.{}.at`", s.info.name)));
            }
        }
        self.set_member(e, Member::Trace);
        Type::Time
    }

    /// The type of `recv`, a `t`, for what a world does not have itself: a world seen from a module with one state
    /// stands for that state (`it.before[k]`).
    pub(super) fn only_state(&mut self, recv: &Expr, t: Type) -> Type {
        let Type::World(m) = t else { return t };
        let Some(s) = self.p.only_state(m) else { return t };
        self.it.typed.only_state.insert(recv.id, s);
        erase(self.p, &self.p.state(s).ty, &[])
    }

    // ---- members of the built-in types ----

    fn core_prop(&mut self, e: &'p Expr, recv: &'p Expr, t: &Type, name: &'p str) -> Option<(Member, Type)> {
        let (head, sig) = self.row(t, name)?;
        if sig.params.is_some() {
            let call = Span { lo: recv.span.hi, ..e.span };
            let d = Diag::error("E-TYPE-MISMATCH", call, format!("`{name}` is called: `x.{name}(..)`"));
            let bare = sig.params.iter().flatten().all(|x| x.default.is_some());
            let d = if bare { d.with_edit(call, format!(".{name}()")) } else { d };
            return Some((Member::Core(head), self.wrong(d)));
        }
        Some((Member::Core(head), erase(self.p, &sig.result, &arguments(t))))
    }

    /// `recv.name(args)`.
    #[inline(never)]
    pub(super) fn method(
        &mut self,
        e: &'p Expr,
        recv: &'p Expr,
        name: &'p str,
        args: &'p [Arg],
        goal: Goal<'_, 'p>,
    ) -> Type {
        let t = self.before(recv);
        let t = self.known(&t);
        // A law reads what an atomic place holds, and what that has.
        let t = if self.undisturbed { self.read(recv, t) } else { t };
        self.it.set(recv, &t);
        let t = self.only_state(recv, t);
        if let Some(d) = self.member_of(&t, name) {
            return self.member_as_value(e, recv, &t, d, args);
        }
        let row = self.row(&t, name).and_then(|(head, sig)| Some((head, sig, sig.params.as_ref()?)));
        let (head, sig, params) = match row {
            // What changes an atomic place may also give what was there.
            Some((head, sig, params)) if sig.kind != OpKind::Rule || head == CoreHead::Atomic => (head, sig, params),
            _ => return self.no_method(e, recv, name, args, t),
        };
        self.set_member(e, Member::Core(head));
        let mut types = arguments(&t);
        types.extend(sig.generics.iter().map(|_| TypeArg::Ty(self.fresh())));
        if let Some(only) = &sig.receiver {
            let only = erase(self.p, only, &types);
            if !self.unify(&t, &only) {
                return self.not_for(recv, name, args, &only, &t);
            }
        }
        // What the place wants says what a function given here has to give, before that function is read. Without one the
        // items say it.
        if let Some((want, _)) = goal
            && !sig.generics.is_empty()
            && !args.is_empty()
        {
            let result = erase(self.p, &sig.result, &types);
            self.unify(&result, want);
        }
        let errors = self.it.errors.len();
        self.member_args(e, recv, name, params, args, &types);
        if self.it.errors.len() == errors {
            self.bounds(e, recv, name, sig, args, &types);
        }
        // What it gives leans on what it is given.
        match &t {
            _ if self.it.errors.len() > errors => Type::Error,
            Type::Decimal(scale, unit) if name == "round" => self.rounded(e, *scale, unit, goal),
            Type::Float(unit) if name == "sqrt" => match dim::root(unit) {
                Some(root) => Type::Float(root),
                None => {
                    let what = format!("the square root of a {} has no unit", self.text(&t));
                    self.wrong(Diag::error("E-UNIT-MISMATCH", recv.span, what))
                }
            },
            Type::Float(unit) if name == "round" && !unit.is_none() => {
                let what = format!("a {} counts in base units: say in which it is to be whole", self.text(&t));
                let note = "divide by one of them: `(x / 1m).round(half_even)`";
                self.wrong(Diag::error("E-UNIT-MISMATCH", recv.span, what).with_note(note))
            }
            _ => erase(self.p, &sig.result, &types),
        }
    }

    /// `x.round(half_even)`: as many digits as its place keeps, else those of the currency, else those `x` has.
    #[inline(never)]
    fn rounded(&mut self, e: &'p Expr, scale: Scale, unit: &Dim, goal: Goal<'_, 'p>) -> Type {
        let wanted = goal.and_then(|(want, _)| match self.it.solver.shallow(want) {
            Type::Decimal(wanted, other) if other == unit && *wanted != Scale::Exact => Some(*wanted),
            _ => None,
        });
        let own = if unit.currency().is_some() { Scale::Currency } else { scale };
        match wanted.unwrap_or(own) {
            Scale::Exact => self.wrong(
                Diag::error("E-TYPE-AMBIG", e.span, "how many digits to keep is not known here")
                    .with_note("write the type where it goes: `let x: Decimal[2] = y.round(half_even);`"),
            ),
            keeps => Type::Decimal(keeps, unit.clone()),
        }
    }

    /// Whether `recv.name` is something without parentheses: a field, or a state of a world, also where the world stands
    /// for its only one.
    fn is_read(&self, recv: &Expr, t: &Type, name: &str) -> bool {
        self.it.typed.only_state.get(recv.id).is_some_and(|s| self.p.state(*s).info.name == *name)
            || crate::offer::members_of(self.p, t).iter().any(|o| o.name == name && !o.form.starts_with('('))
    }

    /// A call of what `t` does not have, or has in another form.
    #[inline(never)]
    fn no_method(&mut self, e: &'p Expr, recv: &'p Expr, name: &'p str, args: &'p [Arg], t: Type) -> Type {
        args.iter().for_each(|a| self.blind(&a.value));
        match self.row(&t, name) {
            Some((_, sig)) if sig.kind == OpKind::Rule => {
                let text = format!("`{name}` changes a place and returns nothing: use it as a statement");
                return self.wrong(Diag::error("E-PLACE-ASSIGN", e.span, text));
            }
            Some(_) => {}
            None => match &t {
                Type::Never | Type::Error => return t,
                Type::Var(_) => return self.ambiguous(recv.span, format!("`.{name}(..)`")),
                _ if self.is_read(recv, &t, name) => {}
                _ => return self.no_member(e, recv, &t, name),
            },
        }
        let call = Span { lo: recv.span.hi, ..e.span };
        let d = Diag::error("E-TYPE-MISMATCH", call, format!("`{name}` is read without parentheses: `x.{name}`"));
        self.wrong(if args.is_empty() { d.with_edit(call, format!(".{name}")) } else { d })
    }

    /// `[1].join(",")`: a member of a List of Text only.
    #[inline(never)]
    fn not_for(&mut self, recv: &'p Expr, name: &str, args: &'p [Arg], only: &Type, t: &Type) -> Type {
        args.iter().for_each(|a| self.blind(&a.value));
        let d = Diag::error("E-TYPE-MISMATCH", recv.span, format!("only {} has `{name}`", self.text(only)));
        let mut d = d.with_expected(self.text(only), self.text(t));
        if name == "join" && matches!(t, Type::List(_)) {
            let end = Span { hi: recv.span.hi, lo: recv.span.hi, ..recv.span };
            d = d
                .with_edit(end, ".map(\"{it}\")")
                .with_note("each becomes a text first: `xs.map(\"{it}\").join(\", \")`");
        }
        self.wrong(d)
    }

    /// Each argument against its parameter, in the order of the parameters: what `start` is, `f` is told.
    fn member_args(
        &mut self,
        e: &'p Expr,
        recv: &'p Expr,
        name: &'p str,
        params: &'p [Param],
        args: &'p [Arg],
        types: &[TypeArg],
    ) {
        let names: Vec<&str> = params.iter().map(|x| x.name.as_str()).collect();
        let slots = match slots_of(&names, args.iter().map(|a| (a.name.as_deref(), a.span))) {
            Ok(slots) => slots,
            Err(d) => {
                args.iter().for_each(|a| self.blind(&a.value));
                // `m.get(k, 0)`: what holds for a key that is not there stands behind the call.
                self.wrong(match (name, args) {
                    ("get", [key, or]) => {
                        let of = receiver(recv, self.p.snippet(recv.span));
                        let (key, or) = (self.p.snippet(key.span), self.p.snippet(or.span));
                        d.with_edit(e.span, format!("({of}.get({key}) else {or})"))
                            .with_note("what holds where nothing is stands behind `else`: `m.get(k) else 0`")
                    }
                    _ => d.with_note(format!("`{name}` takes {}", listed(&names))),
                });
                return;
            }
        };
        for (i, x) in params.iter().enumerate() {
            let want = erase(self.p, &x.ty, types);
            let given = slots.iter().position(|s| *s == i).and_then(|a| args.get(a));
            match (given, &x.default) {
                (Some(a), _) => {
                    if self.check(&a.value, &want, Why::Argument { name: &x.name, of: name }) == Type::Error {
                        self.blame(recv);
                    }
                }
                // `= it`: the key of an item is the item.
                (None, Some(default)) if self.is_identity(default) => {
                    if let Type::Func(from, to) = &want
                        && let [from] = from.as_slice()
                    {
                        self.unify(from, to);
                    }
                }
                (None, Some(_)) => {}
                (None, None) => {
                    let call = Span { lo: recv.span.hi, ..e.span };
                    let text = format!("missing argument `{}`", x.name);
                    self.wrong(
                        Diag::error("E-TYPE-ARITY", call, text).with_note(format!("`{name}` takes {}", listed(&names))),
                    );
                }
            }
        }
    }

    fn is_identity(&self, e: &Expr) -> bool {
        let ExprKind::Lambda(id) = &e.kind else { return false };
        let lambda = self.p.lambda(*id);
        match (&lambda.body, lambda.params.as_slice()) {
            (LambdaBody::Expr(x), [one]) => matches!(&x.kind, ExprKind::Local(name) if name == one),
            _ => false,
        }
    }

    /// `[N: Number]`, `[K: Key]`: what the member asks of its own type parameters.
    #[inline(never)]
    fn bounds(&mut self, e: &'p Expr, recv: &'p Expr, name: &str, sig: &CoreSig, args: &'p [Arg], types: &[TypeArg]) {
        let own = types.len() - sig.generics.len();
        // It only looks: what a number that is written becomes is not decided here.
        let is_unknown = types[..own].iter().filter_map(TypeArg::ty).any(|t| *self.it.solver.shallow(t) == Type::Error);
        for (g, t) in sig.generics.iter().zip(&types[own..]) {
            let TypeArg::Ty(t) = t else { continue };
            // What the function gives, or without one what is in the collection.
            let from = args.first().map_or(recv.span, |a| result_of(self.p, &a.value));
            match (g.bound, self.known(t)) {
                (Bound::Number, Type::Var(_)) if is_unknown => self.it.solver.give_up(t),
                (Bound::Number, Type::Var(_)) => {
                    self.unify(t, &Type::int());
                }
                (Bound::Number, Type::Int(_) | Type::Decimal(..) | Type::Float(_) | Type::Time | Type::Error) => {}
                (Bound::Number, other) => {
                    let text = self.text(&other);
                    self.blame(recv);
                    let d = Diag::error("E-TYPE-MISMATCH", from, format!("`{name}` adds numbers"));
                    self.wrong(d.with_expected("a number or a Time", text));
                }
                (Bound::Key, _) if matches!(sig.result, Ty::Map(..) | Ty::Set(_)) => self.keyed(t, from),
                (Bound::Key, _) => self.ordered(t, from, &format!("what `{name}` puts in order")),
                (Bound::Type | Bound::Dim | Bound::Currency | Bound::Int, _) => {}
            }
        }
        if matches!(name, "contains" | "distinct") {
            self.ordered(&types[0].ty().cloned().unwrap_or(Type::Error), e.span, "the items `==` compares");
        }
    }

    /// An expression whose place says nothing about it, because of another mistake.
    fn blind(&mut self, e: &'p Expr) {
        if !matches!(e.kind, ExprKind::Lambda(_)) {
            self.synth(e);
        }
    }

    /// The row of `name` for a value of type `t`.
    fn row(&self, t: &Type, name: &str) -> Option<(CoreHead, &'p CoreSig)> {
        let head = head(t)?;
        let sig = self.p.core.members.get(head, name).filter(|sig| !sig.on_type)?;
        Some((head, sig))
    }

    /// A member of another language that is no member here, as the text that says the same.
    fn written_elsewhere(&self, e: &Expr, recv: &Expr, t: &Type, name: &str) -> Option<(Edit, String)> {
        let args = if let ExprKind::Method { args, .. } = &e.kind { args.as_slice() } else { &[] };
        let src = self.p.snippet(recv.span);
        let before = receiver(recv, src);
        let whole = |text: String| Edit { span: e.span, text };
        let left_out = |why: &str| {
            let member = Span { lo: recv.span.hi, ..e.span };
            (Edit { span: member, text: String::new() }, format!("{why}: `{name}` is left out"))
        };
        Some(match (name, args) {
            ("iter" | "into_iter" | "iter_mut" | "collect" | "to_vec" | "clone" | "cloned" | "copied" | "copy", []) => {
                left_out("nobody walks or copies a value by hand here")
            }
            ("has" | "contains" | "includes" | "has_key" | "hasKey" | "contains_key" | "containsKey", [key])
                if matches!(t, Type::Map(..)) =>
            {
                let key = self.p.snippet(key.value.span);
                let source = self.p.sources.get(e.span.file).and_then(|f| f.text.get(..e.span.lo as usize));
                let is_denied = source.is_some_and(|text| text.trim_end().ends_with("not"));
                let asked = if is_denied { format!("({key} in {before})") } else { format!("{key} in {before}") };
                (whole(asked), "whether a key is there is asked with `in`: `k in m`".into())
            }
            ("set" | "put" | "insert", [key, value]) if matches!(t, Type::Map(..)) => {
                let (key, value) = (self.p.snippet(key.value.span), self.p.snippet(value.value.span));
                (whole(format!("{before}[{key}] = {value}")), "an entry is written in its place: `m[k] = v;`".into())
            }
            ("reduce" | "inject", [f, start]) if matches!(t, Type::List(_)) => {
                let (f, start) = (self.p.snippet(f.value.span), self.p.snippet(start.value.span));
                (whole(format!("{before}.fold({start}, {f})")), "it is `fold`, and begins with the start".into())
            }
            ("to_string" | "toString" | "to_s" | "str", []) => {
                (whole(format!("\"{}\"", in_text(src)?)), "a value is written into a text in braces".into())
            }
            ("is_empty" | "isEmpty" | "empty", []) if self.names_of(t).iter().any(|n| n == "size") => {
                (whole(format!("{before}.size == 0")), "how many there are is `size`".into())
            }
            ("count" | "count_by" | "countBy", [f]) if matches!(t, Type::List(_) | Type::Set(_)) => {
                let f = self.p.snippet(f.value.span);
                (whole(format!("{before}.filter({f}).size")), "how many are so is the `size` of those that are".into())
            }
            ("max_by" | "maxBy" | "min_by" | "minBy" | "max_by_key" | "min_by_key", [key])
                if matches!(t, Type::List(_)) =>
            {
                let (most, end) = if name.starts_with("max") { ("greatest", "last") } else { ("least", "first") };
                let key = self.p.snippet(key.value.span);
                (
                    whole(format!("{before}.sort({key}).{end}")),
                    format!("the {most} by something is the {end} in its order"),
                )
            }
            ("ceil" | "floor" | "trunc", []) if matches!(t, Type::Float(_) | Type::Decimal(..)) => {
                (whole(format!("{before}.round({name})")), "one member rounds, and is told which way".into())
            }
            ("int" | "to_int" | "toInt", _) if matches!(t, Type::Int(_)) => left_out("it is an `Int`"),
            ("list" | "to_list" | "toList" | "to_a", _) if matches!(t, Type::List(_)) => left_out("it is a `List`"),
            ("is_some" | "isSome", []) if matches!(t, Type::Option(_)) => {
                (whole(format!("{before}.is(Some(_))")), "a variant is asked for by its form".into())
            }
            ("is_none" | "isNone", []) if matches!(t, Type::Option(_)) => {
                (whole(format!("{before} == none")), "a value that is not there is `none`".into())
            }
            _ => return None,
        })
    }

    #[inline(never)]
    fn no_member(&mut self, e: &'p Expr, recv: &'p Expr, t: &Type, name: &str) -> Type {
        if t.is_unknown() || self.is_wrong_in(e) {
            return Type::Error;
        }
        let text = self.text(t);
        let names = self.names_of(t);
        let at = Span { lo: recv.span.hi, ..e.span };
        let word = self.p.snippet(at).find(name).and_then(|i| u32::try_from(i).ok()).map_or(at, |i| {
            let lo = at.lo + i;
            Span { lo, hi: lo + u32::try_from(name.len()).unwrap_or(0), ..at }
        });
        let mut d = Diag::error("E-TYPE-MISMATCH", word, format!("{text} has no `{name}`"));
        let is_world = matches!(t, Type::World(_)) || self.it.typed.only_state.get(recv.id).is_some();
        if let Some((says, edits)) = self.asked_of_a_world(e, recv, name, word).filter(|_| is_world) {
            d.edits.extend(edits);
            return self.wrong(d.with_note(says));
        }
        if let Some((edit, says)) = self.written_elsewhere(e, recv, t, name) {
            return self.wrong(d.with_edit(edit.span, edit.text).with_note(says));
        }
        if let ("reduce" | "inject", ExprKind::Method { args, .. }) = (name, &e.kind)
            && let ([f], Type::List(_)) = (args.as_slice(), t)
        {
            self.blind(&f.value);
            d.message = format!("{text} has no `{name}`: it has `fold`, which begins with a value");
            return self
                .wrong(d.with_note(format!("a sum begins with 0: `xs.fold(0, {})`", self.p.snippet(f.value.span))));
        }
        // `s.card` of a world with the one state `cards`, which also stands for that state.
        let state = self.it.typed.only_state.get(recv.id).map(|s| self.p.state(*s).info.name.clone());
        let other = member_elsewhere(name).map(str::to_string);
        let alike = |n: &String| n.chars().next() == name.chars().next();
        let state = state.filter(|state| nearest(name, std::iter::once(state)).is_some());
        let meant =
            state.or(other.filter(|n| names.contains(n))).or_else(|| nearest(name, names.iter().filter(|n| alike(n))));
        d = match meant {
            Some(n) => {
                let (at, text) = self.written_as(e, t, word, &n);
                d.with_edit(at, text).with_note(format!("did you mean `{n}`?"))
            }
            None if matches!(t, Type::Option(_)) && OUT_OF_AN_OPTION.contains(&name) => {
                self.blame(recv);
                d.with_note(self.none_there(recv))
            }
            None if names.is_empty() => {
                self.blame(recv);
                d
            }
            None if matches!(t, Type::List(_)) && ["to_set", "toSet", "set"].contains(&name) => d.with_note(
                "`distinct` leaves each value once and is a list; a `Set` begins as `Set()` and is filled with `insert`",
            ),
            // What a List has, the `values` and the `keys` of a Map have.
            None if matches!(t, Type::Map(..)) && self.p.core.members.get(CoreHead::List, name).is_some() => {
                self.blame(recv);
                let map = self.p.snippet(recv.span);
                d.with_note(format!("its values have it, and its keys: `{map}.values.{name}`, `{map}.keys.{name}`"))
            }
            None => {
                self.blame(recv);
                d.with_note(format!("it has {}", listed(&names.iter().map(String::as_str).collect::<Vec<_>>())))
            }
        };
        self.wrong(d)
    }

    /// `name` in the place of the `word` in `e`, with parentheses where it is called and without where it is read:
    /// `xs.len()` is `xs.size`. Where it takes something, whoever wrote `e` says what.
    fn written_as(&self, e: &Expr, t: &Type, word: Span, name: &str) -> (Span, String) {
        let form = || crate::offer::members_of(self.p, t).into_iter().find(|o| o.name == name).map(|o| o.form);
        // Whether it is called, and then whether it takes nothing that has to be written.
        let called = match self.row(t, name) {
            Some((_, sig)) => sig.params.as_ref().map(|all| all.iter().all(|x| x.default.is_some())),
            None => form().filter(|form| form.starts_with('(')).map(|form| form.starts_with("()")),
        };
        match (&e.kind, called) {
            (ExprKind::Method { args, .. }, None) if args.is_empty() => {
                (Span { hi: e.span.hi, ..word }, name.to_string())
            }
            (ExprKind::Prop { .. }, Some(true)) => (word, format!("{name}()")),
            _ => (word, name.to_string()),
        }
    }

    /// Every name that can stand behind a value of type `t`.
    fn names_of(&self, t: &Type) -> Vec<String> {
        crate::offer::members_of(self.p, t).into_iter().map(|o| o.name).collect()
    }
}

/// The row group of a built-in type.
pub fn head(t: &Type) -> Option<CoreHead> {
    Some(match t {
        Type::Int(_) => CoreHead::Int,
        Type::Word(_) => CoreHead::Word,
        Type::Decimal(..) => CoreHead::Decimal,
        Type::Float(_) => CoreHead::Float,
        Type::Time => CoreHead::Time,
        Type::Date => CoreHead::Date,
        Type::Url => CoreHead::Url,
        Type::Text => CoreHead::Text,
        Type::Bytes => CoreHead::Bytes,
        Type::List(_) => CoreHead::List,
        Type::Set(_) => CoreHead::Set,
        Type::Map(..) => CoreHead::Map,
        // Over any other type a range has only `in`.
        Type::RangeOf(of) if matches!(**of, Type::Int(_)) => CoreHead::Range,
        Type::Id(_) => CoreHead::Id,
        Type::Atomic(_) => CoreHead::Atomic,
        Type::Array(..) => CoreHead::Array,
        _ => return None,
    })
}

/// What the type parameters of a row are for a value of type `t`: `Self`, then the arguments of the type.
pub fn arguments(t: &Type) -> Vec<TypeArg> {
    let inside = match t {
        Type::List(_) | Type::Set(_) | Type::Map(..) | Type::Atomic(_) => t.inside(),
        Type::Array(item, _) => vec![&**item],
        _ => Vec::new(),
    };
    [t].into_iter().chain(inside).cloned().map(TypeArg::Ty).collect()
}

/// Where the value a function gives is written.
fn result_of(p: &spec_lang_ir::Program, f: &Expr) -> Span {
    match &f.kind {
        ExprKind::Lambda(id) => match &p.lambda(*id).body {
            LambdaBody::Expr(x) => x.span,
            LambdaBody::Block(b) => b.span,
        },
        _ => f.span,
    }
}

fn index(i: usize) -> u32 {
    u32::try_from(i).unwrap_or(u32::MAX)
}

/// `a`, `b` and `c`, for a note.
fn listed(names: &[&str]) -> String {
    match names {
        [] => "no arguments".into(),
        names => names.iter().map(|n| format!("`{n}`")).collect::<Vec<_>>().join(", "),
    }
}
