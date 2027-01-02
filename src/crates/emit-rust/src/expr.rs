//! Expressions: every `ExprKind` as Rust, in the evaluation order `src/crates/lir/README.md` gives.

use crate::code::{As, Code, Fx, Target, of_word, quoted, word};
use crate::kernel::Caller;
use crate::names::{ident, is_literal};
use spec_lang_lir::node::{Expr, ExprKind, Lambda, LambdaBody, Part};
use spec_lang_lir::pending::{self, UNPRINTED};
use spec_lang_lir::{LTy, TypeDef};

impl Fx<'_, '_> {
    /// An expression's owned value.
    pub fn value(&mut self, e: &Expr) -> Code {
        let c = self.expr(e);
        self.owned(c, &e.ty)
    }

    /// Owned values of arguments, each `Some(x)`/`None` where the parameter has a default; one that is only `lent` may be
    /// a place.
    fn call_args(
        &mut self,
        params: &[(bool, String)],
        args: &[Option<Expr>],
        lent: &[bool],
        span: spec_lang_syntax::Span,
    ) -> Vec<Code> {
        let mut out = Vec::new();
        for (i, ((has_default, name), a)) in params.iter().zip(args).enumerate() {
            out.push(match (a, has_default) {
                (Some(e), false) if lent.get(i).is_some_and(|l| *l) => self.placed(true, |f| f.expr(e)),
                (Some(e), false) => self.told(e),
                (Some(e), true) => {
                    let c = self.told(e);
                    Code { text: format!("Some({})", c.text), atomic: true, ..c }
                }
                (None, true) => Code::lit("None"),
                (None, false) => {
                    self.cx.unsupported(span, format!("a call without argument `{name}`, which has no default"));
                    Code::lit("None")
                }
            });
        }
        out
    }

    /// An item of module `of`, as a path from here; `self::` when a local of the body has its name.
    pub fn item(&self, of: spec_lang_ir::ModuleId, name: &str) -> String {
        if self.module == Some(of) && self.locals.contains(name) {
            return format!("self::{name}");
        }
        self.cx.names.path(self.module, of, name)
    }

    /// A value to be shown: an `Int` literal in it that no declaration types says its type itself, else Rust takes it
    /// for an `i32`, which shows as another type's.
    pub fn shown_value(&mut self, e: &Expr) -> Code {
        let around = std::mem::replace(&mut self.spells_ints, true);
        let c = self.value(e);
        self.spells_ints = around;
        c
    }

    /// The value where nothing gives a number in it a type, `let t = 13 * 6;`.
    pub fn untyped(&mut self, e: &Expr) -> Code {
        let around = std::mem::replace(&mut self.spells_ints, true);
        let c = self.expr(e);
        self.spells_ints = around;
        c
    }

    /// What a refusal of this name with this data is made by.
    pub fn refusal(&mut self, name: &str, args: &[Expr]) -> Code {
        // What stands for each is given its type below.
        let items = args.iter().map(|a| self.placed(true, |f| f.shown_value(a))).collect();
        let (mut pre, mut items) = self.args(items, false);
        if self.cx.errors.contains(name) {
            let one = |(c, a): (&Code, &Expr)| {
                // `none`, `[]` and a number say no type by themselves.
                let plain = c.place || a.ty == LTy::Text || a.ty == LTy::Int && !c.simple;
                let ty = if plain { String::new() } else { format!("::<{}>", self.ty(&a.ty)) };
                format!("rt::datum{ty}({})", c.taken())
            };
            let data: Vec<String> = items.iter().zip(args).map(one).collect();
            let text = format!("rt::fail_with({name:?}, vec![{}])", data.join(", "));
            return Code { pre, ..Code::val(text) }.with(&items.iter().collect::<Vec<_>>());
        }
        // What is shown is computed once, and `none` shows only where its type is said.
        for (c, a) in items.iter_mut().zip(args).filter(|(c, _)| !c.place) {
            if matches!(a.ty, LTy::Int | LTy::Text | LTy::Bool) {
                continue;
            }
            let once = self.tmp();
            pre.push(format!("let {once}: {} = {};", self.ty(&a.ty), c.text));
            *c = Code { place: true, copy: self.cx.copy(&a.ty), m: c.m, ..Code::val(once) };
        }
        let data: Vec<String> = items.iter().map(|c| format!("{}.show()", c.receiver())).collect();
        let text = format!("rt::fail({name:?}, vec![{}])", data.join(", "));
        Code { pre, ..Code::val(text) }.m(items.iter().any(|c| c.m))
    }

    pub fn expr(&mut self, e: &Expr) -> Code {
        let around = self.spells_ints;
        self.spells_ints &= is_made_of_parts(&e.kind) || is_of_literals(e);
        self.spells_ints |= compares_literals(e);
        // What a type is made of has parts that are told too, and nothing else has.
        let is_told = self.is_told && (is_made_of_parts(&e.kind) && !matches!(e.kind, ExprKind::Prim { .. }));
        let before = self.written.len();
        let mut c = match (&e.kind, &e.ty) {
            (ExprKind::None, LTy::Option(t)) if !self.is_told => Code::lit(format!("Opt::<{}>::None", self.ty(t))),
            _ => self.placed(is_told, |f| f.printed(e)),
        };
        c.writes = self.written[before..].to_vec();
        self.spells_ints = around;
        c
    }

    /// What `print` gives at a place that says of what type it is, or that does not.
    pub fn placed<T>(&mut self, is_told: bool, print: impl FnOnce(&mut Self) -> T) -> T {
        let around = std::mem::replace(&mut self.is_told, is_told);
        let out = print(self);
        self.is_told = around;
        out
    }

    /// The value for a place that says of what type it is.
    pub fn told(&mut self, e: &Expr) -> Code {
        self.placed(true, |f| f.value(e))
    }

    fn printed(&mut self, e: &Expr) -> Code {
        let lir = self.cx.lir;
        match &e.kind {
            ExprKind::Unit => Code::lit("()"),
            ExprKind::Bool(b) => Code::lit(b.to_string()),
            ExprKind::Int(n) if self.spells_ints && e.ty == LTy::Int => spelled_int(*n),
            ExprKind::Int(n) => self.int(*n, &e.ty),
            ExprKind::Float(x) => self.named(Code::lit(self.cx.float(x.get())), &e.ty),
            ExprKind::Text(t) => self.named(Code::lit(format!("String::from({})", quoted(t))), &e.ty),
            ExprKind::Bytes(b) => {
                let text = format!("{}(b\"{}\".to_vec())", self.cx.runtime_type("Bytes"), b.escape_ascii());
                Code { simple: b.is_empty(), ..Code::val(text) }
            }
            ExprKind::Interp(parts) => self.interp(parts),
            ExprKind::Local(n) => {
                let n = ident(n);
                let (atomic, text) = if self.lent.contains_key(&n) { (false, format!("*{n}")) } else { (true, n) };
                let last = atomic && self.cx.moves.takes(e);
                Code { place: true, copy: self.cx.copy(&e.ty), atomic, last, ..Code::lit(text) }
            }
            ExprKind::Const(c) => {
                let d = lir.constant(*c);
                let p = self.item(d.info.module, self.cx.names.constant(*c));
                if is_literal(lir, *c) {
                    return if matches!(d.value.kind, ExprKind::Text(_)) {
                        Code::val(format!("{p}.to_string()"))
                    } else {
                        Code::lit(p)
                    };
                }
                let m = self.cx.const_m(*c);
                let made = self.call(p, m, Vec::new());
                if !crate::decls::is_kept(self.cx, *c) {
                    return made;
                }
                Code { text: format!("*{}", made.text), place: true, atomic: false, copy: self.cx.copy(&e.ty), ..made }
            }
            ExprKind::State(s) => Code {
                text: format!("m.{}", self.cx.state(*s)),
                place: true,
                atomic: true,
                m: true,
                copy: self.cx.copy(&e.ty),
                ..Code::default()
            },
            ExprKind::Variant { ty, tag } => {
                Code::lit(format!("{}::{}", self.cx.type_path(*ty, self.module), self.cx.names.variant(*ty, *tag)))
            }
            ExprKind::Some(x) => {
                let c = self.value(x);
                Code { text: format!("Opt::Some({})", c.text), atomic: true, simple: false, ..c }
            }
            ExprKind::None => Code::lit("Opt::None"),
            ExprKind::Construct { ty, tag, args } => self.construct(*ty, *tag, args, e.span),
            ExprKind::CallFn { func, args } => {
                let f = lir.func(*func);
                let params: Vec<(bool, String)> =
                    f.params.iter().map(|p| (p.default.is_some(), p.name.clone())).collect();
                let lent = self.cx.lent_by(&f.params, &f.body);
                let args = self.call_args(&params, args, &lent, e.span);
                let p = self.item(f.info.module, self.cx.names.func(*func));
                let m = self.cx.fn_m(*func);
                self.call_lending(p, m, args, &lent)
            }
            ExprKind::CallRule { rule, args } if self.caller != Caller::Rule => self.call_outside(*rule, args),
            ExprKind::CallRule { rule, args } => {
                let r = lir.rule(*rule);
                let params: Vec<(bool, String)> =
                    r.params.iter().map(|p| (p.default.is_some(), p.name.clone())).collect();
                let lent = self.cx.lent_by(&r.params, &r.body);
                let args = self.call_args(&params, args, &lent, e.span);
                let p = self.item(r.info.module, self.cx.names.rule(*rule));
                self.call_lending(p, true, args, &lent)
            }
            ExprKind::Effect { handler, op, args, .. } => {
                if let Some(sent) = self.send(*handler, *op, args) {
                    return sent;
                }
                let args = args.iter().map(|a| self.told(a)).collect();
                let p = format!("crate::machine::{}", self.cx.names.op(*handler, *op));
                self.call(p, true, args)
            }
            ExprKind::EffectRead { handler, op, .. } => {
                let p = format!("crate::machine::{}", self.cx.names.op(*handler, *op));
                self.call(p, true, Vec::new())
            }
            ExprKind::Prim { op, args, fits, .. } => self.prim(*op, args, *fits, &e.ty),
            ExprKind::Lambda(l) => self.lambda_value(l),
            ExprKind::CallLambda { callee, args } => {
                let mut items = vec![self.expr(callee)];
                items.extend(args.iter().map(|a| self.told(a)));
                let (pre, items) = self.args(items, true);
                let tuple = tuple_text(items[1..].iter().map(|c| c.text.clone()).collect());
                Code {
                    pre,
                    text: format!("{}.call(m, {tuple})?", items[0].receiver()),
                    atomic: true,
                    m: true,
                    fail: true,
                    ..Code::default()
                }
            }
            ExprKind::Field { recv, ty, index, name } => {
                let r = self.expr(recv);
                let boxed = self.cx.is_boxed(*ty, None, *index);
                let f = ident(name);
                if self.cx.is_word(*ty, *index) {
                    let text = of_word(&format!("{}.{f}", r.receiver()));
                    return Code { text, atomic: true, simple: r.simple && r.place, copy: true, place: false, ..r };
                }
                let text = if boxed { format!("(*{}.{f})", r.receiver()) } else { format!("{}.{f}", r.receiver()) };
                Code { text, atomic: true, simple: r.simple && r.place, copy: self.cx.copy(&e.ty), ..r }
            }
            ExprKind::VariantField { recv, ty, name, by_tag } => {
                let r = self.expr(recv);
                let path = self.cx.type_path(*ty, self.module);
                let mut arms = Vec::new();
                let all = by_tag.iter().all(Option::is_some);
                for (tag, i) in by_tag.iter().enumerate() {
                    let Some(i) = i else { continue };
                    let boxed = self.cx.is_boxed(*ty, Some(tag as u32), *i);
                    let read = if boxed {
                        "(**x).clone()".to_string()
                    } else if self.cx.copy(&e.ty) {
                        "*x".into()
                    } else {
                        "x.clone()".into()
                    };
                    arms.push(format!(
                        "{path}::{} {{ {}: x, .. }} => {read},",
                        self.cx.names.variant(*ty, tag as u32),
                        ident(name)
                    ));
                }
                if !all {
                    arms.push(format!(
                        "_ => return Err(rt::stop(\"E-TYPE-MISMATCH\", \"this variant has no `{name}`\")),"
                    ));
                }
                let fail = !all;
                Code {
                    pre: r.pre.clone(),
                    text: format!("match {} {{ {} }}", r.reference(), arms.join(" ")),
                    atomic: true,
                    m: r.m,
                    fail: r.fail || fail,
                    ..Code::default()
                }
            }
            ExprKind::WorldState { recv, state } => {
                let r = self.expr(recv);
                let text = format!("{}.{}", r.receiver(), self.cx.names.state(*state));
                Code { text, atomic: true, copy: self.cx.copy(&e.ty), ..r }
            }
            ExprKind::EventArg { recv, name, by_rule } => {
                let r = self.expr(recv);
                let mut arms = Vec::new();
                for (rule, i) in by_rule {
                    if i.is_none() {
                        continue;
                    }
                    let read = if self.cx.copy(&e.ty) { "*x" } else { "x.clone()" };
                    arms.push(format!(
                        "crate::machine::Event::{} {{ {}: x, .. }} => {read},",
                        self.cx.names.event(*rule),
                        ident(name)
                    ));
                }
                arms.push(format!("#[allow(unreachable_patterns)] _ => return Err(rt::stop(\"E-TYPE-MISMATCH\", \"the event has no argument `{name}`\")),"));
                Code {
                    pre: r.pre.clone(),
                    text: format!("match {} {{ {} }}", r.reference(), arms.join(" ")),
                    atomic: true,
                    m: r.m,
                    fail: true,
                    ..Code::default()
                }
            }
            ExprKind::With { recv, ty, changes } => self.with(recv, *ty, changes),
            ExprKind::Is { value, pat } => self.is(value, pat),
            ExprKind::If { cond, then, els } => self.if_(cond, then, els),
            ExprKind::Logic { op, left, right } => self.logic(*op, left, right),
            ExprKind::Compare { first, links } => self.compare(first, links),
            ExprKind::Else { value, fallback, unwrap } => self.else_(value, fallback, *unwrap),
            ExprKind::Fail { name, args, .. } => {
                let c = self.refusal(name, args);
                Code { text: format!("return Err({})", c.text), fail: true, ..c }
            }
            ExprKind::Match { scrutinee, arms } => self.match_(scrutinee, arms),
            ExprKind::Block(b) => self.block_value(b),
            ExprKind::Hole(h) => Code { text: format!("return Err(rt::hole({h:?}))"), fail: true, ..Code::op("") },
            ExprKind::Tuple(xs) => {
                let items = xs.iter().map(|x| self.value(x)).collect();
                let (pre, items) = self.args(items, false);
                Code {
                    pre,
                    text: tuple_text(items.iter().map(|c| c.text.clone()).collect()),
                    atomic: true,
                    ..Code::default()
                }
                .with(&items.iter().collect::<Vec<_>>())
            }
            ExprKind::List(xs) if matches!(e.ty, LTy::Array(..)) => {
                self.collection(xs, &e.ty, "[{}]", "<[{}; 0]>::default()")
            }
            ExprKind::List(xs) => self.collection(xs, &e.ty, "vec![{}]", "Vec::<{}>::new()"),
            ExprKind::SetOf(xs) => self.collection(xs, &e.ty, "BTreeSet::from([{}])", "BTreeSet::<{}>::new()"),
            ExprKind::MapOf(pairs) => {
                if pairs.is_empty() {
                    let t = match &e.ty {
                        LTy::Map(k, v) => format!("{}, {}", self.ty(k), self.ty(v)),
                        _ => "(), ()".into(),
                    };
                    return Code::val(format!("BTreeMap::<{t}>::new()"));
                }
                let mut items = Vec::new();
                for (k, v) in pairs {
                    items.push(self.value(k));
                    items.push(self.value(v));
                }
                let (pre, items) = self.args(items, false);
                let entries: Vec<String> =
                    items.chunks(2).map(|kv| format!("({}, {})", kv[0].text, kv[1].text)).collect();
                Code { pre, text: format!("rt::map_of(vec![{}])", entries.join(", ")), atomic: true, ..Code::default() }
                    .with(&items.iter().collect::<Vec<_>>())
            }
            ExprKind::Range { lo, hi, inclusive } => {
                let items = vec![self.value(lo), self.value(hi)];
                let (pre, items) = self.args(items, false);
                let range = if lo.ty == LTy::Int { "Range".into() } else { self.cx.runtime_type("Interval") };
                Code {
                    pre,
                    text: format!("{range} {{ lo: {}, hi: {}, inclusive: {inclusive} }}", items[0].text, items[1].text),
                    atomic: false,
                    ..Code::default()
                }
                .with(&items.iter().collect::<Vec<_>>())
            }
            // A rule that fails has undone its writes.
            ExprKind::TryCall(x) => {
                let c = self.value(x);
                let text = format!("rt::settle({})?", crate::code::caught(&c));
                Code { text, atomic: true, m: c.m, fail: true, ..Code::default() }
            }
            ExprKind::Project { value, path } => self.project(value, path, &e.ty),
            ExprKind::Cast(x) => {
                let c = self.expr(x);
                let c = self.stored(c, &x.ty);
                if e.ty == LTy::Date {
                    let text = format!("{}::of({})?", self.cx.runtime_type("Date"), c.text);
                    return Code { text, atomic: true, place: false, simple: false, fail: true, ..c };
                }
                self.named(c, &e.ty)
            }
            ExprKind::Step { .. }
            | ExprKind::Await { .. }
            | ExprKind::Look { .. }
            | ExprKind::All { .. }
            | ExprKind::Race { .. } => self.of_task(e),
            ExprKind::Engine { op, args } => self.engine(*op, args, e),
            ExprKind::Liveness { trace, here, within, pred } => {
                self.liveness(trace, here.as_deref(), within.as_deref(), pred)
            }
            ExprKind::Emit { .. }
            | ExprKind::Start { .. }
            | ExprKind::ToData(_)
            | ExprKind::FromData { .. }
            | ExprKind::Iter { .. } => {
                self.cx.unsupported(e.span, pending::name(&e.kind));
                Code::lit(UNPRINTED)
            }
        }
    }

    /// `t.within(d, p)`, `t.eventually(p)`.
    fn liveness(&mut self, trace: &Expr, here: Option<&Expr>, within: Option<&Expr>, pred: &Expr) -> Code {
        let mut items = vec![self.expr(trace)];
        // The world after a step is the first that counts.
        items.push(match here {
            None => Code::lit("0"),
            Some(x) => {
                let c = self.expr(x);
                let after = if matches!(x.ty, LTy::Step(_)) { ".after" } else { "" };
                let at = if after.is_empty() { c.reference() } else { format!("&{}{after}", c.receiver()) };
                Code { text: format!("rt::trace::Moment::index({at})"), atomic: true, place: false, ..c }
            }
        });
        items.push(match within {
            None => Code::lit("None"),
            Some(d) => {
                let c = self.value(d);
                Code { text: format!("Some({})", c.text), atomic: true, ..c }
            }
        });
        items.push(match &pred.kind {
            ExprKind::Lambda(l) => self.lambda_inline(l, false),
            _ => {
                let f = self.expr(pred);
                Code { text: format!("|world| {}.call(m, (world.clone(),))", f.receiver()), place: false, m: true, ..f }
            }
        });
        let (pre, items) = self.args(items, false);
        let [trace, here, within, pred] = items.as_slice() else { return Code::lit(UNPRINTED) };
        let trace = self.lend(trace);
        let text = format!("rt::ahead::comes({trace}, {}, {}, {})?", here.text, within.text, pred.text);
        Code { pre, ..Code::val(text) }.failing().m(items.iter().any(|c| c.m))
    }

    fn collection(&mut self, xs: &[Expr], ty: &LTy, full: &str, empty: &str) -> Code {
        if xs.is_empty() {
            let item = match ty {
                LTy::List(t) | LTy::Array(t, _) | LTy::Set(t) => self.ty(t),
                _ => "()".into(),
            };
            return Code::val(empty.replace("{}", &item));
        }
        let items = xs.iter().map(|x| self.value(x)).collect();
        let (pre, items) = self.args(items, false);
        let list: Vec<String> = items.iter().map(|c| c.text.clone()).collect();
        Code { pre, text: full.replace("{}", &list.join(", ")), atomic: true, ..Code::default() }
            .with(&items.iter().collect::<Vec<_>>())
    }

    fn interp(&mut self, parts: &[Part]) -> Code {
        let mut fmt = String::new();
        let mut items = Vec::new();
        for p in parts {
            match p {
                Part::Lit(l) => fmt.push_str(&l.replace('{', "{{").replace('}', "}}")),
                Part::Show(x) => match (&x.kind, &x.ty) {
                    (ExprKind::Int(n), LTy::Int) => fmt.push_str(&n.to_string()),
                    _ => {
                        fmt.push_str("{}");
                        let around = std::mem::replace(&mut self.spells_ints, true);
                        let c = self.expr(x);
                        self.spells_ints = around;
                        let c = if matches!(x.ty, LTy::Text | LTy::Url | LTy::Token) {
                            self.stored(c, &x.ty)
                        } else {
                            let shown = if x.ty == LTy::Date { "text" } else { "show" };
                            Code {
                                text: format!("{}.{shown}()", c.receiver()),
                                atomic: true,
                                place: false,
                                simple: false,
                                ..c
                            }
                        };
                        items.push(c);
                    }
                },
            }
        }
        if items.is_empty() {
            return Code::lit(format!("String::from({})", quoted(&fmt)));
        }
        let (pre, items) = self.args(items, false);
        if let ("{}", [one]) = (fmt.as_str(), items.as_slice()) {
            // `"{x}"` of a Text is `x`: whoever needs it for itself makes the copy.
            return Code { pre, ..one.clone() };
        }
        // A constant is shown as it is: no `String` is made of it first.
        let arg = |c: &Code| crate::prim::str_literal(&c.text).map_or_else(|| c.receiver(), str::to_string);
        let args: Vec<String> = items.iter().map(arg).collect();
        Code { pre, text: format!("format!({}, {})", quoted(&fmt), args.join(", ")), atomic: true, ..Code::default() }
            .with(&items.iter().collect::<Vec<_>>())
    }

    fn construct(
        &mut self,
        ty: spec_lang_ir::TypeId,
        tag: Option<u32>,
        args: &[Option<Expr>],
        span: spec_lang_syntax::Span,
    ) -> Code {
        let lir = self.cx.lir;
        let fields = match (&lir.ty(ty).def, tag) {
            (TypeDef::Record { fields }, None) => fields,
            (TypeDef::Sum { variants }, Some(t)) => match variants.get(t as usize) {
                Some(v) => &v.fields,
                None => {
                    self.cx.unsupported(span, "a constructor of no variant");
                    return Code::lit("()");
                }
            },
            _ => {
                self.cx.unsupported(span, "a constructor of a type that is neither a record nor a sum");
                return Code::lit("()");
            }
        };
        let path = self.cx.type_path(ty, self.module);
        let variant = tag.map(|t| self.cx.names.variant(ty, t).to_string());
        if crate::decls::needs_new(self.cx, fields) {
            let params: Vec<(bool, String)> = fields.iter().map(|f| (f.default.is_some(), f.name.clone())).collect();
            let args = self.call_args(&params, args, &[], span);
            let m = crate::decls::new_m(self.cx, fields);
            let ctor = match &variant {
                Some(v) => format!("{path}::{}", crate::decls::ctor_name(v)),
                None => format!("{path}::new"),
            };
            return self.call(ctor, m, args);
        }
        let mut items = Vec::new();
        for a in args {
            match a {
                Some(e) => items.push(self.told(e)),
                None => {
                    self.cx.unsupported(span, "a field left out that has no default");
                    items.push(Code::lit("()"));
                }
            }
        }
        let (pre, items) = self.args(items, false);
        let inits: Vec<String> = fields
            .iter()
            .zip(&items)
            .enumerate()
            .map(|(i, (f, c))| {
                let boxed = self.cx.is_boxed(ty, tag, i as u32);
                let v = if boxed { format!("Box::new({})", c.text) } else { c.text.clone() };
                let n = ident(&f.name);
                if v == n { n } else { format!("{n}: {v}") }
            })
            .collect();
        // A record is a struct with braces also where it has no fields; a variant without them has none.
        let literal = variant.is_none() || !inits.is_empty();
        let head = match variant {
            Some(v) => format!("{path}::{v}"),
            None => path,
        };
        let text = if literal { format!("{head} {{ {} }}", inits.join(", ")) } else { head };
        // A struct literal is not an operand where a block may follow (`for`, `match`, `if`).
        Code { pre, text, atomic: !literal, ..Code::default() }.with(&items.iter().collect::<Vec<_>>())
    }

    fn with(&mut self, recv: &Expr, ty: spec_lang_ir::TypeId, changes: &[(u32, Expr)]) -> Code {
        let lir = self.cx.lir;
        let TypeDef::Record { fields } = &lir.ty(ty).def else {
            self.cx.unsupported(recv.span, "`.with` on a type that is not a record");
            return Code::lit("()");
        };
        if changes.is_empty() {
            return self.value(recv);
        }
        let mut items = vec![self.value(recv)];
        items.extend(changes.iter().map(|(_, x)| self.told(x)));
        let (mut pre, items) = self.args(items, false);
        let any_m = items.iter().any(|c| c.m);
        let t = self.tmp();
        let mut body = vec![format!("let mut {t} = {};", items[0].text)];
        let mut fail = items.iter().any(|c| c.fail);
        let mut m = any_m;
        for ((i, _), c) in changes.iter().zip(&items[1..]) {
            let f = &fields[*i as usize];
            let v = self.tmp();
            body.push(format!("let {v} = {};", c.text));
            if let Some(check) = self.check(&f.check, &v, &format!("field `{}`", f.name)) {
                body.push(check);
                fail = true;
                m |= self.cx.dty_m(&f.check);
            }
            let boxed = self.cx.is_boxed(ty, None, *i);
            let v = match () {
                () if boxed => format!("Box::new({v})"),
                () if self.cx.is_word(ty, *i) => word(&v),
                () => v,
            };
            body.push(format!("{t}.{} = {v};", ident(&f.name)));
        }
        pre.append(&mut body);
        Code { pre, text: t, atomic: true, m, fail, ..Code::default() }
    }

    /// A statement checking `v` (a reference-able name) against `d`, or nothing when the check cannot fail.
    pub fn check(&mut self, d: &spec_lang_lir::DTy, v: &str, what: &str) -> Option<String> {
        if self.cx.trivial(d) {
            return None;
        }
        let f = crate::dty::conform_fn(self.cx, d);
        let m = if self.cx.dty_m(d) { "m, " } else { "" };
        let looked_at = match v.strip_prefix('*') {
            _ if self.lent.contains_key(v) => v.to_string(),
            Some(n) if self.lent.contains_key(n) => n.to_string(),
            _ => format!("&{v}"),
        };
        Some(format!("rt::claim(crate::conform::{f}({m}{looked_at})?, {what:?})?;"))
    }

    /// A lambda as a value: its captured locals copied now.
    fn lambda_value(&mut self, l: &Lambda) -> Code {
        let tys: Vec<LTy> = l.params.iter().map(|(_, t)| t.clone()).collect();
        let pty = self.cx.tuple_ty(&tys, self.module);
        let body = self.apart(&l.captures, |fx| fx.lambda_body(l, true, false));
        let pat = tuple_text(l.params.iter().map(|(n, _)| crate::code::declared(&ident(n), &body)).collect());
        let m = crate::code::declared("m", &body);
        let head = format!(
            "Fun::new(move |{m}: &mut crate::machine::Machine, {pat}: {pty}| -> R<{}> {{ {body} }})",
            self.ty(&l.result)
        );
        if l.captures.is_empty() {
            return Code::val(head);
        }
        let copies: Vec<String> = l
            .captures
            .iter()
            .filter(|(n, t)| !self.cx.copy(t) || self.lent.contains_key(&ident(n)))
            .map(|(n, _)| self.own_copy("let", &ident(n)))
            .collect();
        if copies.is_empty() {
            return Code::val(head);
        }
        Code::val(format!("{{ {} {head} }}", copies.join(" ")))
    }

    /// A lambda written where a primitive calls it: a closure over the body's locals, `m` included.
    /// One that `gives_stored` gives what its value holds.
    pub fn lambda_inline(&mut self, l: &Lambda, gives_stored: bool) -> Code {
        let m = self.cx.lambda_m(l);
        let result = if gives_stored { l.result.bare() } else { &l.result };
        let own = crate::cx::given_anew(&l.body);
        // An item is lent; what goes from one call to the next, a fold's first, is not.
        let is_lent = |i: usize| i + 1 == l.params.len();
        let by_ref = |i: usize, (n, t): &(String, LTy)| is_lent(i) && !self.cx.copy(t) && !own.contains(n);
        let refs: Vec<bool> = l.params.iter().enumerate().map(|(i, p)| by_ref(i, p)).collect();
        let around = self.lent.clone();
        for ((n, _), by_ref) in l.params.iter().zip(&refs) {
            if *by_ref {
                self.lent.insert(ident(n), As::Whole)
            } else {
                self.lent.remove(&ident(n))
            };
        }
        let mut body = self.lambda_body(l, false, gives_stored);
        self.lent = around;
        let mut params = Vec::new();
        for (i, (n, t)) in l.params.iter().enumerate() {
            let is_read = crate::code::uses(&body, &ident(n));
            let name = crate::code::declared(&ident(n), &body);
            params.push(match (refs[i], is_lent(i)) {
                (true, _) => format!("{name}: &{}", self.ty(t)),
                (_, false) => format!("{name}: {}", self.ty(t)),
                _ if self.cx.copy(t) && is_read => format!("&{name}: &{}", self.ty(t)),
                _ => {
                    if is_read {
                        body = format!("let {name} = {name}.to_owned(); {body}");
                    }
                    format!("{name}: &{}", self.ty(t))
                }
            });
        }
        Code {
            text: format!("|{}| -> R<{}> {{ {body} }}", params.join(", "), self.ty(result)),
            atomic: false,
            m,
            simple: true,
            ..Code::default()
        }
    }

    fn lambda_body(&mut self, l: &Lambda, own_m: bool, gives_stored: bool) -> String {
        let targets = std::mem::replace(&mut self.targets, vec![Target::Fn]);
        let saved = (targets, self.has_m, std::mem::replace(&mut self.gives_stored, gives_stored), self.gives_told);
        self.gives_told = true;
        if own_m {
            self.has_m = true;
        }
        // A capture the body assigns is the body's own copy.
        let assigned = spec_lang_lir::walk::locals(&l.body).written;
        let own: Vec<_> = l.captures.iter().filter(|(n, _)| assigned.contains(n)).cloned().collect();
        let mut out: Vec<String> = own.iter().map(|(n, _)| self.own_copy("let mut", &ident(n))).collect();
        let lent = self.lent.clone();
        own.iter().for_each(|(n, _)| {
            self.lent.remove(&ident(n));
        });
        match &l.body {
            LambdaBody::Expr(x) => {
                let c = self.given_back(x);
                out.extend(c.pre.iter().cloned());
                out.push(crate::code::ok(&c.text));
            }
            LambdaBody::Block(b) => out.extend(self.fn_body(b, &l.result)),
        }
        (self.targets, self.has_m, self.gives_stored, self.gives_told) = saved;
        self.lent = lent;
        out.join(" ")
    }

    /// `let n = n.clone();`: a copy that takes the local's name.
    fn own_copy(&self, words: &str, n: &str) -> String {
        let copy = if self.lent.contains_key(n) { "to_owned" } else { "clone" };
        format!("{words} {n} = {n}.{copy}();")
    }

    /// What `print` gives where these locals are copies, lent by nobody.
    fn apart(&mut self, copies: &[(String, LTy)], print: impl FnOnce(&mut Self) -> String) -> String {
        let lent = self.lent.clone();
        for (n, _) in copies {
            self.lent.remove(&ident(n));
        }
        let text = print(self);
        self.lent = lent;
        text
    }
}

/// `(a,)`, `(a, b)`, `()`.
pub fn tuple_text(items: Vec<String>) -> String {
    match items.len() {
        0 => "()".into(),
        1 => format!("({},)", items[0]),
        _ => format!("({})", items.join(", ")),
    }
}

/// Whether the type of its value is that of its parts, and no declaration's.
fn is_made_of_parts(kind: &ExprKind) -> bool {
    match kind {
        ExprKind::Prim { op, .. } => !crate::value::on_stored(*op),
        ExprKind::Int(_)
        | ExprKind::Some(_)
        | ExprKind::Tuple(_)
        | ExprKind::List(_)
        | ExprKind::SetOf(_)
        | ExprKind::MapOf(_)
        | ExprKind::If { .. }
        | ExprKind::Else { .. }
        | ExprKind::Match { .. }
        | ExprKind::Block(_) => true,
        _ => false,
    }
}

/// Whether the number is worked out of literals alone, so that nothing in it has a type.
pub fn is_of_literals(e: &Expr) -> bool {
    e.ty == LTy::Int
        && match &e.kind {
            ExprKind::Int(_) => true,
            ExprKind::Prim { args, .. } => !args.is_empty() && args.iter().all(is_of_literals),
            ExprKind::If { then, els, .. } => is_of_literals(then) && is_of_literals(els),
            ExprKind::Match { arms, .. } => arms.iter().all(|a| is_of_literals(&a.value)),
            _ => false,
        }
}

/// Whether it compares numbers that nothing gives a type, `2000000000 * 2 > 1`: too much for an `i32`.
fn compares_literals(e: &Expr) -> bool {
    let ExprKind::Compare { first, links } = &e.kind else { return false };
    let sides = || std::iter::once(&**first).chain(links.iter().map(|(_, right)| right));
    sides().all(is_of_literals) && sides().any(|x| !matches!(x.kind, ExprKind::Int(_)))
}

/// `n` with its type.
pub fn spelled_int(n: i128) -> Code {
    let c = int_lit(n);
    Code { text: spelled(&c.text), ..c }
}

/// `2_i128` for the literal `2`: what a method is called on has a type.
pub fn spelled(text: &str) -> String {
    let digits = text.strip_prefix('-').unwrap_or(text);
    let bare = !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit());
    if bare { format!("{text}_i128") } else { text.to_string() }
}

pub fn int_lit(n: i128) -> Code {
    if n == i128::MIN {
        return Code::lit("Int::MIN");
    }
    let digits = n.unsigned_abs().to_string();
    let text = if n.unsigned_abs() > i32::MAX as u128 { format!("{digits}_i128") } else { digits };
    if n < 0 { Code { atomic: false, ..Code::lit(format!("-{text}")) } } else { Code::lit(text) }
}
