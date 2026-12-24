//! Expressions. Evaluation is left to right as the language says: where C++
//! leaves the order of siblings open and it could show, they are bound to
//! temporaries in order first.

use super::pattern::is_place;
use super::prims::{self, Helper};
use super::{Caller, Code, Declared, Fx, Ret, value};
use crate::headers::Apart;
use crate::names::string_literal;
use spec_lang_ir::{HandlerId, TypeId};
use spec_lang_lir::facts::Effects;
use spec_lang_lir::node::*;
use spec_lang_lir::pending::{self, UNPRINTED};
use spec_lang_lir::{DTy, LTy, Param, Prim, walk};
use spec_lang_syntax::Span;
use std::fmt::Write;

impl<'g, 'a> Fx<'g, 'a> {
    /// `e` as a C++ expression.
    pub fn expr(&mut self, e: &Expr) -> Code {
        match self.g.apart(e) {
            Some(apart) => self.call_apart(apart, e),
            None => self.here(e),
        }
    }

    /// The value of a default that is a function of its own, as that function gives it.
    pub fn opened(&mut self, default: &Expr) -> String {
        self.here(default).at(2)
    }

    fn call_apart(&mut self, apart: &Apart<'a>, e: &Expr) -> Code {
        let mut args: Vec<String> = self.g.needs_ctx(e).then(|| self.ctx(e.span)).into_iter().collect();
        args.extend(apart.reads.iter().map(|p| self.local(&p.name)));
        let ns = self.g.module_ns(apart.module);
        Code::atom(format!("{ns}::{}({})", apart.name, args.join(", ")))
    }

    fn here(&mut self, e: &Expr) -> Code {
        match &e.kind {
            ExprKind::Unit => Code::atom("rt::unit"),
            ExprKind::Bool(b) => Code::atom(if *b { "true" } else { "false" }),
            ExprKind::Int(n) => value::number(*n, &e.ty),
            ExprKind::Float(x) => match &e.ty {
                LTy::Qty(_, dim) => value::quantity(&value::float(*x), dim),
                _ => value::float(*x),
            },
            ExprKind::Text(t) => value::named(Code::atom(format!("{}s", string_literal(t))), &e.ty),
            ExprKind::Bytes(data) => value::bytes(data),
            ExprKind::Interp(parts) => self.interp(parts),
            ExprKind::Local(n) => Code::atom(self.local(n)),
            ExprKind::Const(c) => Code::atom(self.g.const_ref(*c)),
            ExprKind::State(s) => Code::atom(format!("{}.{}", self.ctx(e.span), self.g.member(*s))),
            ExprKind::Variant { ty, tag } => Code::atom(self.variant(*ty, *tag, "{}")),
            ExprKind::Some(x) => Code::atom(format!("rt::some({})", self.expr(x).at(2))),
            ExprKind::None => Code::atom(format!("{}{{}}", self.g.ty(&e.ty))),
            ExprKind::Construct { ty, tag, args } => self.construct(*ty, *tag, args),
            ExprKind::CallFn { func, args } => {
                let d = self.g.lir.func(*func);
                let lead = if self.g.fn_ctx(*func) { Some(self.ctx(e.span)) } else { None };
                self.call(&self.g.fn_name(*func), lead, &d.params, args, &e.ty, &self.g.facts.expr(e))
            }
            ExprKind::CallRule { rule, args } if self.caller != Caller::Rule => self.call_outside(*rule, args, e),
            ExprKind::CallRule { rule, args } => {
                let d = self.g.lir.rule(*rule);
                let lead = Some(self.ctx(e.span));
                self.call(&self.g.rule_name(*rule), lead, &d.params, args, &e.ty, &self.g.facts.expr(e))
            }
            ExprKind::Effect { handler, op, args, .. } => {
                let o = &self.g.lir.handler(*handler).ops[*op as usize];
                let target = format!("{}.{}", self.handler(*handler, e.span), self.g.op_name(*handler, *op));
                let refs: Vec<&Expr> = args.iter().collect();
                let void = o.result == LTy::Unit;
                let lead = self.g.op_ctx(*handler, *op).then(|| self.ctx(e.span));
                let call = self.ordered(&refs, None, &e.ty, &self.g.facts.expr(e), |a| {
                    let args: Vec<String> = lead.into_iter().chain(a.iter().map(|x| x.at(2))).collect();
                    let call = format!("{target}({})", args.join(", "));
                    if void { Code::new(format!("{call}, rt::unit"), 1) } else { Code::atom(call) }
                });
                self.sent(*handler, *op, call, e)
            }
            ExprKind::EffectRead { handler, op, .. } => {
                let lead = if self.g.op_ctx(*handler, *op) { self.ctx(e.span) } else { String::new() };
                Code::atom(format!("{}.{}({lead})", self.handler(*handler, e.span), self.g.op_name(*handler, *op)))
            }
            ExprKind::Prim { op, args, .. } => {
                if let (Prim::IntWrap, Some((name, sides))) = (op, prims::wrapping(args, &e.ty)) {
                    let call = |a: &[Code]| Code::atom(format!("rt::{name}({}, {})", a[0].at(2), a[1].at(2)));
                    return self.ordered(&sides, None, &e.ty, &Effects::default(), call);
                }
                let refs: Vec<&Expr> = args.iter().collect();
                let g = self.g;
                self.ordered(&refs, prims::lent(Helper::Op(*op)), &e.ty, &self.g.facts.expr(e), |a| {
                    prims::on(g, *op, &refs, a, &e.ty)
                })
            }
            ExprKind::Cast(x) => {
                let given = value::inside(&self.expr(x), &x.ty);
                match e.ty {
                    LTy::Date => Code::atom(format!("rt::to_date({})", given.at(2))),
                    _ => value::named(given, &e.ty),
                }
            }
            // Kept, a function has the type that is written for it: no two lambdas of C++ have one type.
            ExprKind::Lambda(l) => Code::atom(format!("{}{{{}}}", self.g.ty(&e.ty), self.lambda(l, false).at(2))),
            ExprKind::CallLambda { callee, args } => {
                let mut refs: Vec<&Expr> = vec![callee];
                refs.extend(args.iter());
                self.ordered(&refs, None, &e.ty, &self.g.facts.expr(e), |a| {
                    Code::atom(format!(
                        "{}({})",
                        a[0].at(16),
                        a[1..].iter().map(|x| x.at(2)).collect::<Vec<_>>().join(", ")
                    ))
                })
            }
            ExprKind::Field { recv, ty, index, .. } => {
                Code::atom(self.g.field(&self.expr(recv).at(16), *ty, None, *index))
            }
            ExprKind::VariantField { recv, ty, name, .. } => {
                let read = self.g.names.accessors[ty.index()].get(name).map_or("", String::as_str);
                Code::atom(format!("{}.{read}()", self.expr(recv).at(16)))
            }
            ExprKind::WorldState { recv, state } => {
                Code::atom(format!("{}.{}", self.expr(recv).at(16), self.g.state_field(*state)))
            }
            ExprKind::EventArg { recv, name, by_rule } => {
                let table: Vec<String> = by_rule
                    .iter()
                    .filter_map(|(r, i)| i.map(|i| format!("{{{}, {i}}}", self.g.rule_const(*r))))
                    .collect();
                Code::atom(format!(
                    "{}.arg<{}>({}, {{{}}})",
                    self.expr(recv).at(16),
                    self.g.ty(&e.ty),
                    string_literal(name),
                    table.join(", ")
                ))
            }
            ExprKind::With { recv, ty, changes } => self.with(recv, *ty, changes),
            ExprKind::Is { value, pat } => self.is(value, pat),
            ExprKind::If { cond, then, els } => {
                if needs_statements(e) {
                    return self.iife(e);
                }
                let c = self.expr(cond).at(3);
                Code::new(format!("{c} ? {} : {}", self.expr(then).at(3), self.expr(els).at(2)), 2)
            }
            ExprKind::Logic { op, left, right } => {
                let (l, r) = (self.expr(left), self.expr(right));
                match op {
                    Logic::And => Code::new(format!("{} && {}", l.at(4), r.at(5)), 4),
                    Logic::Or => Code::new(format!("{} || {}", l.at(5), r.at(5)), 3),
                    Logic::Implies => Code::new(format!("!{} || {}", l.at(15), r.at(5)), 3),
                }
            }
            ExprKind::Compare { first, links } => self.compare(e, first, links),
            ExprKind::Else { value, fallback, unwrap } => self.else_(value, fallback, *unwrap),
            ExprKind::Fail { name, args, .. } => {
                let refs: Vec<&Expr> = args.iter().collect();
                let name = string_literal(name);
                self.ordered(&refs, None, &e.ty, &self.g.facts.expr(e), |a| {
                    let mut all = vec![name.clone()];
                    all.extend(a.iter().map(|x| x.at(2)));
                    Code::atom(format!("rt::fail({})", all.join(", ")))
                })
            }
            ExprKind::Match { .. } | ExprKind::Block(_) => self.iife(e),
            ExprKind::Hole(h) => Code::atom(format!("rt::hole({})", string_literal(h))),
            ExprKind::Tuple(xs) | ExprKind::List(xs) | ExprKind::SetOf(xs) => {
                // A braced list is evaluated in order.
                let items = match &e.kind {
                    ExprKind::Tuple(_) => self.together(&xs.iter().collect::<Vec<_>>()),
                    _ => xs.iter().map(|x| self.expr(x).at(2)).collect(),
                };
                let items = items.join(", ");
                // The braces of the array in a `std::array` too: left out, some compilers warn.
                let items = if let LTy::Array(..) = e.ty { format!("{{{items}}}") } else { items };
                Code::atom(format!("{}{{{items}}}", self.g.ty(&e.ty)))
            }
            ExprKind::MapOf(pairs) => {
                let items: Vec<String> =
                    pairs.iter().map(|(k, v)| format!("{{{}}}", self.together(&[k, v]).join(", "))).collect();
                let distinct = pairs.iter().all(|(k, _)| matches!(k.kind, ExprKind::Int(_) | ExprKind::Text(_)))
                    && (1..pairs.len()).all(|i| pairs[..i].iter().all(|(k, _)| !same_literal(k, &pairs[i].0)));
                if distinct {
                    Code::atom(format!("{}{{{}}}", self.g.ty(&e.ty), items.join(", ")))
                } else {
                    Code::atom(format!("rt::map_of<{}>({{{}}})", self.g.ty(&e.ty), items.join(", ")))
                }
            }
            ExprKind::Range { lo, hi, inclusive } => {
                let (lo, hi) = (self.expr(lo).at(2), self.expr(hi).at(2));
                Code::atom(format!("{}{{{lo}, {hi}, {inclusive}}}", self.g.ty(&e.ty)))
            }
            ExprKind::TryCall(call) => Code::atom(format!("rt::try_call({})", self.thunk(call))),
            ExprKind::Project { value, path } => self.project(value, path),
            ExprKind::Step { .. }
            | ExprKind::Await { .. }
            | ExprKind::Look { .. }
            | ExprKind::All { .. }
            | ExprKind::Race { .. } => self.of_task(e),
            ExprKind::Engine { op, args } => self.engine(*op, args, e),
            ExprKind::Liveness { trace, here, within, pred } => {
                self.liveness(trace, here.as_deref(), within.as_deref(), pred)
            }
            // What `expand` has made calls of rules.
            ExprKind::Emit { .. }
            | ExprKind::Start { .. }
            | ExprKind::ToData(_)
            | ExprKind::FromData { .. }
            | ExprKind::Iter { .. } => {
                self.g.unsupported(e.span, pending::name(&e.kind));
                Code::atom(UNPRINTED)
            }
        }
    }

    /// A value of a type the context already names: an empty collection or `none` is `{}`.
    pub fn expr_typed(&mut self, e: &Expr) -> String {
        match &e.kind {
            _ if self.g.is_apart(e) => self.expr(e).at(2),
            ExprKind::None => "{}".into(),
            ExprKind::List(xs) | ExprKind::SetOf(xs) if xs.is_empty() => "{}".into(),
            ExprKind::MapOf(xs) if xs.is_empty() => "{}".into(),
            _ => self.expr(e).at(2),
        }
    }

    /// `t.eventually(p)`, `t.within(d, p)`: from a step the world after it, from a world that one, else the start.
    fn liveness(&mut self, trace: &Expr, here: Option<&Expr>, within: Option<&Expr>, pred: &Expr) -> Code {
        let trace = self.expr(trace).at(16);
        let from = match here {
            Some(x) if x.ty == LTy::World => self.expr(x).at(16),
            Some(step) => format!("{}.after", self.expr(step).at(16)),
            None => format!("{trace}.states.front()"),
        };
        let within = within.map_or("{}".to_string(), |d| self.expr(d).at(2));
        let pred = self.arg(pred, prims::lent(Helper::Comes).is_some()).at(2);
        Code::atom(format!("rt::comes({trace}, {from}.moment, {within}, {pred})"))
    }

    /// A handler about to be asked for something: the machine keeps what a refused rule goes back to.
    fn handler(&mut self, h: HandlerId, span: Span) -> String {
        let ctx = self.ctx(span);
        format!("{ctx}.use({ctx}.{})", self.g.names.handlers[h.index()].field)
    }

    /// `lent`: to a helper that calls a function and forgets it ([`prims::lent`]), so a lambda may refer to the locals around
    /// it. Any other is kept.
    fn arg(&mut self, e: &Expr, lent: bool) -> Code {
        match &e.kind {
            ExprKind::Lambda(l) if lent => self.lambda(l, true),
            _ => self.expr(e),
        }
    }

    /// The parts of a tuple or a pair: evaluated in order, but copied only when all of them are there.
    fn together(&mut self, parts: &[&Expr]) -> Vec<String> {
        let mut items = Vec::new();
        for (i, x) in parts.iter().enumerate() {
            let code = self.expr(x);
            let mut later = Effects::default();
            parts[i + 1..].iter().for_each(|x| later.add(&self.g.facts.expr(x)));
            items.push(if refers(x) && self.writes_to(&later, x) { copied(&code) } else { code }.at(2));
        }
        items
    }

    /// Whether what does `fx` writes a state or a local that `e` reads.
    pub fn writes_to(&self, fx: &Effects, e: &Expr) -> bool {
        let read = self.g.facts.expr(e);
        !fx.writes.is_disjoint(&read.reads) || !fx.locals_written.is_disjoint(&read.locals_read)
    }

    /// Siblings in the language's order: plain when C++ may pick any order, else through temporaries. `fx` is
    /// what evaluating all of it does.
    fn ordered(
        &mut self,
        parts: &[&Expr],
        lent: Option<usize>,
        ty: &LTy,
        fx: &Effects,
        build: impl FnOnce(&[Code]) -> Code,
    ) -> Code {
        self.push_scope();
        let mut body = String::new();
        let codes = self.siblings(parts, lent, "arg", &Effects::default(), fx, &mut body);
        let built = build(&codes);
        self.pop_scope();
        if body.is_empty() {
            return built;
        }
        Code::atom(format!("[&]() -> {} {{\n{body}return {};\n}}()", self.g.ty(ty), built.at(2)))
    }

    /// Siblings as operands of one C++ expression: one that must come before a later one, or before what the
    /// expression does `then`, is bound in `out` first. What it is handed by reference is not there any more
    /// once something `meanwhile` writes that place.
    pub fn siblings(
        &mut self,
        parts: &[&Expr],
        lent: Option<usize>,
        name: &str,
        then: &Effects,
        meanwhile: &Effects,
        out: &mut String,
    ) -> Vec<Code> {
        let mut fx: Vec<Effects> = parts.iter().map(|p| self.g.facts.expr(p)).collect();
        fx.push(then.clone());
        let mut codes = Vec::new();
        for (i, p) in parts.iter().enumerate() {
            let code = self.arg(p, lent == Some(i));
            codes.push(if fx[i + 1..].iter().all(|later| fx[i].commutes(later)) {
                if !self.g.by_value(&p.ty) && refers(p) && self.writes_to(meanwhile, p) { copied(&code) } else { code }
            } else {
                let name = self.fresh(name);
                let _ = writeln!(out, "const auto {name} = {};", code.at(2));
                Code::atom(name)
            });
        }
        codes
    }

    fn interp(&mut self, parts: &[Part]) -> Code {
        let mut items = Vec::new();
        for p in parts {
            match p {
                // A C string ends at the first NUL, a Text does not.
                Part::Lit(l) => items.push(format!("{}{}", string_literal(l), if l.contains('\0') { "s" } else { "" })),
                Part::Show(x) if is_text(&x.ty) => items.push(value::inside(&self.expr(x), &x.ty).at(2)),
                Part::Show(x) if x.ty == LTy::Date => items.push(format!("rt::written({})", self.expr(x).at(2))),
                Part::Show(x) => items.push(format!("rt::str({})", self.expr(x).at(2))),
            }
        }
        match (parts, items.as_slice()) {
            ([], _) => Code::atom("rt::Text{}"),
            ([Part::Show(x)], [one]) if is_text(&x.ty) => Code::atom(one.clone()),
            // A braced list is evaluated in order.
            _ => Code::atom(format!("rt::concat({{{}}})", items.join(", "))),
        }
    }

    /// A variant as a value; `fields` is its braced field list.
    fn variant(&self, ty: TypeId, tag: u32, fields: &str) -> String {
        if self.g.is_enum(ty) {
            self.g.variant_name(ty, tag)
        } else {
            format!("{}{{{}{fields}}}", self.g.type_name(ty), self.g.variant_name(ty, tag))
        }
    }

    fn construct(&mut self, ty: TypeId, tag: Option<u32>, args: &[Option<Expr>]) -> Code {
        // Designated initializers run in field order; a field not given takes its default member initializer.
        let mut items = Vec::new();
        for ((i, a), f) in (0..).zip(args).zip(self.g.fields(ty, tag)) {
            let written = || f.default.as_ref().filter(|_| self.g.default_in_struct(f).is_none());
            if let Some(a) = a.as_ref().or_else(written) {
                items.push(format!(".{} = {}", self.g.field_name(ty, tag, i), self.expr_typed(a)));
            }
        }
        let braces = format!("{{{}}}", items.join(", "));
        let value = match tag {
            Some(tag) => self.variant(ty, tag, &braces),
            None => format!("{}{braces}", self.g.type_name(ty)),
        };
        if !self.g.checks(&DTy::Named(ty)) {
            return Code::atom(value);
        }
        Code::atom(format!("rt::checked({value})"))
    }

    /// A call of a `fn` or a rule. Trailing arguments not given use the C++ default argument; any other is written
    /// out: where it stands when it is closed, else after every given one, with the earlier parameters in scope.
    pub fn call(
        &mut self,
        name: &str,
        lead: Option<String>,
        params: &[Param],
        args: &[Option<Expr>],
        ty: &LTy,
        fx: &Effects,
    ) -> Code {
        let finish = |mut all: Vec<String>| {
            if let Some(l) = &lead {
                all.insert(0, l.clone());
            }
            let call = format!("{name}({})", all.join(", "));
            if *ty == LTy::Unit { Code::new(format!("{call}, rt::unit"), 1) } else { Code::atom(call) }
        };
        if let Some(exprs) = self.handed_over(params, args) {
            return self.ordered(&exprs, None, ty, fx, |a| finish(a.iter().map(|x| x.at(2)).collect()));
        }
        let mut body = String::new();
        let names = self.in_steps(params, args, &mut body);
        Code::atom(format!("[&]() -> {} {{\n{body}return {};\n}}()", self.g.ty(ty), finish(names).at(2)))
    }

    /// How many arguments a call writes: the last are left to the defaults of the C++ function.
    fn written(&self, params: &[Param], args: &[Option<Expr>]) -> usize {
        let given = args.iter().rposition(Option::is_some).map_or(0, |i| i + 1);
        if given == params.len() { given } else { given.max(self.g.first_cpp_default(params)) }
    }

    /// The arguments a call writes, unless a default that stands for one reads the parameters before it.
    pub fn handed_over<'e>(&self, params: &'e [Param], args: &'e [Option<Expr>]) -> Option<Vec<&'e Expr>> {
        let of = |i: usize| args[i].as_ref().or_else(|| params[i].default.as_ref().filter(|d| super::closed(d)));
        let given = self.written(params, args);
        (0..given).map(of).collect()
    }

    /// The arguments of a call as locals: those that are given, then the defaults, which read them.
    pub fn in_steps(&mut self, params: &[Param], args: &[Option<Expr>], body: &mut String) -> Vec<String> {
        let given = self.written(params, args);
        self.push_scope();
        let mut names = vec![String::new(); given];
        for i in 0..given {
            if let Some(a) = &args[i] {
                names[i] = self.fresh("arg");
                let _ = writeln!(body, "const auto {} = {};", names[i], self.expr(a).at(2));
            }
        }
        for i in 0..given {
            if let (None, Some(d)) = (&args[i], &params[i].default) {
                names[i] = self.fresh("arg");
                let _ = writeln!(body, "const auto {} = {};", names[i], self.expr(d).at(2));
            }
            self.bind(&params[i].name, &names[i].clone());
        }
        self.pop_scope();
        names
    }

    /// A lambda. Captured locals are copied when it is made; one that is only lent to a call may refer to them.
    fn lambda(&mut self, l: &Lambda, immediate: bool) -> Code {
        self.push_scope();
        let params: Vec<String> = l
            .params
            .iter()
            .map(|(n, t)| {
                let Declared { mark, name, .. } = self.declare(n);
                format!("{mark}{} {name}", self.g.param_ty(t))
            })
            .collect();
        let outer_ctx = std::mem::replace(&mut self.ctx_used, false);
        let outer_members = std::mem::take(&mut self.members);
        let (body, explicit) = match &l.body {
            LambdaBody::Expr(x) if !needs_statements(x) => {
                (format!("return {};", self.expr(x).at(2)), x.ty != l.result || matches!(x.ty, LTy::Unit))
            }
            LambdaBody::Expr(x) => {
                let mut out = String::new();
                self.tail(x, &mut out, Ret::Value);
                (out, true)
            }
            LambdaBody::Block(b) => {
                let mut out = String::new();
                self.block(b, &mut out, Ret::Value);
                (out, true)
            }
        };
        self.pop_scope();
        let writes_capture = !walk::locals(&l.body).written.is_empty();
        let by_reference = immediate && !writes_capture;
        let capture = if by_reference {
            "&".to_string()
        } else {
            // `=` copies the locals. Of a member it would copy `this`, and what is kept may outlive the object.
            let machine = self.ctx_used.then(|| "&ctx".to_string());
            let members = self.members.iter().map(|m| format!("{m} = {m}"));
            std::iter::once("=".to_string()).chain(machine).chain(members).collect::<Vec<_>>().join(", ")
        };
        if !by_reference && self.ctx_used && self.ctx.as_deref() != Some("ctx") {
            self.g.unsupported(self.span, "a lambda that keeps a machine of another name");
        }
        self.ctx_used |= outer_ctx;
        self.members.extend(outer_members);
        let ret = if explicit { format!(" -> {}", self.g.ty(&l.result)) } else { String::new() };
        let mutable = if writes_capture { " mutable" } else { "" };
        Code::atom(format!("[{capture}]({}){mutable}{ret} {{\n{body}\n}}", params.join(", ")))
    }

    fn with(&mut self, recv: &Expr, ty: TypeId, changes: &[(u32, Expr)]) -> Code {
        let fields = self.g.fields(ty, None);
        self.push_scope();
        let copy = self.fresh("changed");
        let mut body = format!("auto {copy} = {};\n", self.expr(recv).at(2));
        let mut claims = String::new();
        for (i, x) in changes {
            let f = &fields[*i as usize];
            let _ = writeln!(body, "{copy}.{} = {};", self.g.field_name(ty, None, *i), self.expr_typed(x));
            if let Some(c) = self.conform(&f.check, &self.g.field(&copy, ty, None, *i)) {
                let _ = writeln!(claims, "rt::claim({c}, {});", string_literal(&format!("field `{}`", f.name)));
            }
        }
        self.pop_scope();
        Code::atom(format!("[&] {{\n{body}{claims}return {copy};\n}}()"))
    }

    fn compare(&mut self, whole: &Expr, first: &Expr, links: &[(Prim, Expr)]) -> Code {
        let link = |op: Prim, left: Code, right: Code| {
            if op.is_containment() { prims::apply(op, &[right, left]) } else { prims::apply(op, &[left, right]) }
        };
        if let [(op, right)] = links {
            return self.ordered(&[first, right], None, &whole.ty, &self.g.facts.expr(whole), |a| {
                link(*op, a[0].clone(), a[1].clone())
            });
        }
        // A chain: each right side runs once, and only while every earlier link held.
        let repeatable =
            |e: &Expr| matches!(e.kind, ExprKind::Local(_) | ExprKind::Int(_) | ExprKind::Text(_) | ExprKind::Const(_));
        self.push_scope();
        let mut body = String::new();
        let mut left = self.expr(first);
        if !repeatable(first) {
            let name = self.fresh("left");
            let _ = writeln!(body, "const auto {name} = {};", left.at(2));
            left = Code::atom(name);
        }
        let all_plain = body.is_empty() && links.iter().all(|(_, x)| repeatable(x));
        if all_plain {
            let mut terms = Vec::new();
            for (op, x) in links {
                let right = self.expr(x);
                terms.push(link(*op, left, right.clone()).at(5));
                left = right;
            }
            self.pop_scope();
            return Code::new(terms.join(" && "), 4);
        }
        for (op, x) in links {
            let name = self.fresh("right");
            let _ = writeln!(body, "const auto {name} = {};", self.expr(x).at(2));
            let _ = writeln!(body, "if (!({})) return false;", link(*op, left, Code::atom(name.clone())).s);
            left = Code::atom(name);
        }
        self.pop_scope();
        Code::atom(format!("[&]() -> bool {{\n{body}return true;\n}}()"))
    }

    fn else_(&mut self, value: &Expr, fallback: &Expr, unwrap: bool) -> Code {
        let fx = self.g.facts.expr(value);
        let v = self.expr(value);
        if !unwrap && !fx.can_fail() {
            return v;
        }
        let simple = |e: &Expr| {
            matches!(
                e.kind,
                ExprKind::Local(_)
                    | ExprKind::Int(_)
                    | ExprKind::Text(_)
                    | ExprKind::Bool(_)
                    | ExprKind::Const(_)
                    | ExprKind::Variant { .. }
            )
        };
        if unwrap && !fx.can_fail() && simple(fallback) {
            return Code::atom(format!("{}.value_or({})", v.at(16), self.expr(fallback).at(2)));
        }
        let f = self.thunk(fallback);
        let name = if unwrap { "unwrap_or" } else { "or_else" };
        Code::atom(format!("rt::{name}([&] {{ return {}; }}, {f})", v.at(2)))
    }

    /// `[&] { return e; }`, or with statements when `e` needs them.
    pub fn thunk(&mut self, e: &Expr) -> String {
        if needs_statements(e) {
            let mut out = String::new();
            self.push_scope();
            self.tail(e, &mut out, Ret::Value);
            self.pop_scope();
            format!("[&]() -> {} {{\n{out}\n}}", self.g.ty(&e.ty))
        } else if matches!(e.ty, LTy::Unit) {
            format!("[&]() -> rt::Unit {{ return {}; }}", self.expr(e).at(2))
        } else {
            format!("[&] {{ return {}; }}", self.expr(e).at(2))
        }
    }

    /// An expression that needs statements, as a lambda called at once.
    fn iife(&mut self, e: &Expr) -> Code {
        let mut out = String::new();
        self.push_scope();
        self.tail(e, &mut out, Ret::Value);
        self.pop_scope();
        Code::atom(format!("[&]() -> {} {{\n{out}\n}}()", self.g.ty(&e.ty)))
    }
}

/// What `"{x}"` prints without quotes.
fn is_text(ty: &LTy) -> bool {
    *ty.bare() == LTy::Text
}

fn same_literal(a: &Expr, b: &Expr) -> bool {
    match (&a.kind, &b.kind) {
        (ExprKind::Int(x), ExprKind::Int(y)) => x == y,
        (ExprKind::Text(x), ExprKind::Text(y)) => x == y,
        _ => false,
    }
}

/// An Int literal: `5_i`, of any size that fits 128 bits.
pub fn int_literal(n: i128) -> Code {
    if n == i128::MIN {
        Code::atom("rt::Int::min()")
    } else if n < 0 {
        Code::new(format!("-{}_i", n.unsigned_abs()), 15)
    } else {
        Code::atom(format!("{n}_i"))
    }
}

/// Whether C++ has `e` as a reference to where it stands: a state, a local, a field, or what the runtime gives as an
/// `Item`.
pub fn refers(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::If { then, els, .. } => refers(then) && refers(els),
        _ => is_place(e) || container(e).is_some(),
    }
}

/// The value at a place, which may change after.
fn copied(place: &Code) -> Code {
    Code::atom(format!("auto({})", place.at(2)))
}

/// Whether what C++ refers to with `e` is there after the expression: no item of a value that has no place.
pub fn stands(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::If { then, els, .. } => stands(then) && stands(els),
        _ => is_place(e) || container(e).is_some_and(stands),
    }
}

/// The list or the map of which the runtime gives an item by reference (`Item` in `rt/collections.hpp`).
fn container(e: &Expr) -> Option<&Expr> {
    match &e.kind {
        ExprKind::Prim {
            op:
                Prim::ListIndex
                | Prim::MapIndex
                | Prim::ArrayIndex
                | Prim::ListFirst
                | Prim::ListLast
                | Prim::ListMin
                | Prim::ListMax
                | Prim::ListMinBy
                | Prim::ListMaxBy,
            args,
            ..
        } => args.first(),
        ExprKind::Field { recv, .. } => container(recv),
        _ => None,
    }
}

/// Whether C++ needs statements for `e`: a block, a match, or an `if` with one of them in a branch.
pub fn needs_statements(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Block(_) | ExprKind::Match { .. } => true,
        ExprKind::If { then, els, .. } => needs_statements(then) || needs_statements(els),
        _ => false,
    }
}
