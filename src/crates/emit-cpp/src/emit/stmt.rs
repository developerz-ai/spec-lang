//! Statements, places, and bodies that end by giving a value.

use super::expr::{needs_statements, refers, stands};
use super::prims::{self, Helper};
use super::{Code, Declared, Fx};
use crate::names::string_literal;
use spec_lang_lir::facts::Effects;
use spec_lang_lir::node::*;
use spec_lang_lir::{LTy, Param, Prim, walk};
use std::fmt::Write;

/// What `return` means where a body is printed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ret {
    /// The C++ function returns the value.
    Value,
    /// The C++ function is `void`: the value is evaluated and dropped.
    Void,
}

impl<'g, 'a> Fx<'g, 'a> {
    /// The statements that end with the value of `e`.
    pub fn tail(&mut self, e: &Expr, out: &mut String, ret: Ret) {
        match &e.kind {
            ExprKind::Block(b) => self.block(b, out, ret),
            ExprKind::Match { scrutinee, arms } => self.match_(scrutinee, arms, out, ret, true),
            ExprKind::If { cond, then, els } if needs_statements(e) => {
                let _ = writeln!(out, "if ({}) {{", self.expr(cond).s);
                self.push_scope();
                self.tail(then, out, ret);
                self.pop_scope();
                out.push_str("} else {\n");
                self.push_scope();
                self.tail(els, out, ret);
                self.pop_scope();
                out.push_str("}\n");
            }
            _ => self.give(e, out, ret),
        }
    }

    /// `return e;`, as the body's kind of return.
    fn give(&mut self, e: &Expr, out: &mut String, ret: Ret) {
        match ret {
            Ret::Value => {
                let _ = writeln!(out, "return {};", self.expr(e).at(2));
            }
            Ret::Void => {
                self.discard(e, out);
            }
        }
    }

    /// `e;` for its effects.
    pub fn discard(&mut self, e: &Expr, out: &mut String) {
        if matches!(e.kind, ExprKind::Unit) {
            return;
        }
        let code = self.expr(e);
        let is_call = matches!(
            e.kind,
            ExprKind::CallFn { .. }
                | ExprKind::CallRule { .. }
                | ExprKind::Effect { .. }
                | ExprKind::Engine { .. }
                | ExprKind::Step { .. }
                | ExprKind::Look { .. }
                | ExprKind::All { .. }
                | ExprKind::Race { .. }
                | ExprKind::Fail { .. }
                | ExprKind::Hole(_)
        );
        if code.s == "rt::unit" {
            // `core.crash()`: a call that does nothing.
        } else if is_call {
            let _ = writeln!(out, "{};", without_value(&code));
        } else {
            let _ = writeln!(out, "static_cast<void>({});", code.s);
        }
    }

    /// The statements of a block, in a scope of their own. A block that can end without `return` gives `()`.
    pub fn block(&mut self, b: &Block, out: &mut String, ret: Ret) {
        self.nested(b, out, ret);
        if ret == Ret::Value && !walk::diverges(&b.stmts) {
            if b.ty == LTy::Unit {
                out.push_str("return rt::unit;\n");
            } else {
                out.push_str("rt::stop(\"E-RUNTIME\", \"a block ended without the value it gives\");\n");
            }
        }
    }

    pub(super) fn nested(&mut self, b: &Block, out: &mut String, ret: Ret) {
        self.push_scope();
        for s in &b.stmts {
            self.stmt(s, out, ret);
        }
        self.pop_scope();
    }

    pub fn stmt(&mut self, s: &Stmt, out: &mut String, ret: Ret) {
        match &s.kind {
            StmtKind::Let { name, mutable, check, value, ty } => {
                let v = self.expr(value);
                let Declared { mark: unused, name: cpp, .. } = self.declare(name);
                let konst = if *mutable { "" } else { "const " };
                // A variable that is assigned later keeps its declared type, whatever the first value's C++ type.
                let decl = if *mutable || matches!(value.ty, LTy::Never) { self.g.ty(ty) } else { "auto".into() };
                let _ = writeln!(out, "{unused}{konst}{decl} {cpp} = {};", v.at(2));
                if let Some(c) = check.as_ref().and_then(|c| self.conform(c, &cpp)) {
                    let _ = writeln!(out, "rt::claim({c}, {});", string_literal(&format!("`{name}`")));
                }
            }
            StmtKind::Assign { place, value } => self.assign(place, value, out),
            StmtKind::Mutate { place, op, args, was } => self.mutate(place, *op, args, was.as_deref(), out),
            StmtKind::Expr(e) => match &e.kind {
                ExprKind::Match { scrutinee, arms } => self.match_(scrutinee, arms, out, Ret::Void, false),
                ExprKind::Block(b) if !walk::returns(&b.stmts) => {
                    out.push_str("{\n");
                    self.nested(b, out, Ret::Void);
                    out.push_str("}\n");
                }
                ExprKind::Block(_) => {
                    let mut body = String::new();
                    self.tail(e, &mut body, Ret::Void);
                    let _ = writeln!(out, "[&] {{\n{body}}}();");
                }
                _ => self.discard(e, out),
            },
            StmtKind::Return(v) => match (v, ret) {
                (Some(e), Ret::Value) => {
                    let _ = writeln!(out, "return {};", self.expr(e).at(2));
                }
                (Some(e), Ret::Void) => {
                    self.discard(e, out);
                    out.push_str("return;\n");
                }
                (None, Ret::Value) => out.push_str("return rt::unit;\n"),
                (None, Ret::Void) => out.push_str("return;\n"),
            },
            StmtKind::Assert(e) => {
                let _ = writeln!(out, "rt::check({});", self.expr(e).s);
            }
            StmtKind::For { var, iter, body, .. } => {
                // The list is read once, before the loop: a place the body may change is copied first, and an item of
                // a value that has no place, which is gone when the loop begins.
                let mut items = self.expr(iter).at(2);
                if refers(iter) && (!stands(iter) || self.writes_to(&self.g.facts.block(body), iter)) {
                    let copy = self.fresh("items");
                    let _ = writeln!(out, "const auto {copy} = {items};");
                    items = copy;
                }
                self.push_scope();
                let Declared { mark: unused, name, .. } = self.declare(var);
                // A `std::vector<bool>` that has no place gives stand-ins for its items, which are no `bool`.
                let of_bools = matches!(iter.ty.bare(), LTy::List(of) if *of.bare() == LTy::Bool);
                let item = if of_bools { "const bool" } else { "const auto&" };
                let _ = writeln!(out, "for ({unused}{item} {name} : {items}) {{");
                self.nested(body, out, ret);
                self.pop_scope();
                out.push_str("}\n");
            }
            StmtKind::While { cond, body } => {
                let _ = writeln!(out, "while ({}) {{", self.expr(cond).s);
                out.push_str("rt::tick();\n");
                self.nested(body, out, ret);
                out.push_str("}\n");
            }
            StmtKind::If { cond, then, els } => {
                let _ = writeln!(out, "if ({}) {{", self.expr(cond).s);
                self.nested(then, out, ret);
                let mut els = els.as_ref();
                // `else { if c { .. } }` reads as `else if`.
                while let Some(b) = els {
                    match b.stmts.as_slice() {
                        [Stmt { kind: StmtKind::If { cond, then, els: next }, .. }] => {
                            let _ = writeln!(out, "}} else if ({}) {{", self.expr(cond).s);
                            self.nested(then, out, ret);
                            els = next.as_ref();
                        }
                        _ => {
                            out.push_str("} else {\n");
                            self.nested(b, out, ret);
                            els = None;
                        }
                    }
                }
                out.push_str("}\n");
            }
            StmtKind::Match { scrutinee, arms } => self.match_statements(scrutinee, arms, out, ret),
            StmtKind::Expect { subject, expect } => self.expect(subject, expect, out),
        }
    }

    fn expect(&mut self, subject: &Expr, expect: &Expected, out: &mut String) {
        let answer = self.answer(subject, expect);
        let _ = writeln!(out, "rt::test::step({answer});");
    }

    /// How `subject` went against what is expected of it, as an `rt::test::Answer`.
    pub fn answer(&mut self, subject: &Expr, expect: &Expected) -> String {
        let subject = match expect {
            Expected::Value(_) => self.thunk(subject),
            Expected::Fail { .. } => {
                let mut body = String::new();
                self.push_scope();
                self.tail(subject, &mut body, Ret::Void);
                self.pop_scope();
                format!("[&] {{\n{body}}}")
            }
        };
        self.against(&subject, expect)
    }

    /// The same for a call of a test's steps, which are no declaration of the program. The arguments are names.
    pub fn answer_of_call(
        &mut self,
        name: &str,
        params: &[Param],
        args: &[Option<Expr>],
        ty: &LTy,
        expect: &Expected,
    ) -> String {
        let machine = self.ctx(self.span);
        let call = self.call(name, Some(machine), params, args, ty, &Effects::default());
        let subject = match expect {
            Expected::Value(_) => format!("[&]() -> {} {{ return {}; }}", self.g.ty(ty), call.at(2)),
            Expected::Fail { .. } => format!("[&] {{ {}; }}", without_value(&call)),
        };
        self.against(&subject, expect)
    }

    fn against(&mut self, subject: &str, expect: &Expected) -> String {
        match expect {
            Expected::Value(x) => format!("rt::test::gives({subject}, {})", self.thunk(x)),
            Expected::Fail { name, args } => {
                let data: Vec<String> = args.iter().map(|a| format!("rt::Dyn{{{}}}", self.expr(a).at(2))).collect();
                let data = if data.is_empty() { String::new() } else { format!(", {{{}}}", data.join(", ")) };
                let wanted = format!("[&] {{ return rt::Failure{{{}{data}}}; }}", string_literal(name));
                format!("rt::test::refuses({subject}, {wanted})")
            }
        }
    }

    // ---- writes ----

    /// The keys of a place as names, so the place can be said twice; `out` binds the others in order.
    fn named_keys(&mut self, keys: Vec<Code>, exprs: &[&Expr], out: &mut String) -> Vec<Code> {
        let named = |e: &Expr| matches!(e.kind, ExprKind::Local(_));
        let mut all = Vec::new();
        for (key, e) in keys.into_iter().zip(exprs) {
            all.push(if named(e) {
                key
            } else {
                let name = self.fresh("key");
                let _ = writeln!(out, "const auto {name} = {};", key.at(2));
                Code::atom(name)
            });
        }
        all
    }

    /// The place `steps` name inside `root`: every key must be there (Missing).
    fn walk_place(&self, root: &str, steps: &[PlaceStep], keys: &[String]) -> String {
        let mut keys = keys.iter();
        let mut at = root.to_string();
        for step in steps {
            at = match step {
                PlaceStep::Field { ty, index } => self.g.field(&at, *ty, None, *index),
                PlaceStep::ArrayIndex(_) => format!("rt::item({at}, {})", keys.next().map_or("", String::as_str)),
                PlaceStep::MapKey(_) | PlaceStep::ListIndex(_) => {
                    format!("rt::slot({at}, {})", keys.next().map_or("", String::as_str))
                }
            };
        }
        at
    }

    /// The root of a place as C++ reads it.
    fn root(&mut self, p: &Place) -> String {
        match &p.root {
            PlaceRoot::State(s) => format!("{}.{}", self.ctx(self.span), self.g.member(*s)),
            PlaceRoot::Local(n) => self.local(n),
        }
    }

    /// A place inside a state as `rt::Atomic` writes it: the state, and the path into it with its keys.
    fn state_place(&self, root: &str, steps: &[PlaceStep], keys: &[Code]) -> String {
        if steps.is_empty() {
            return root.to_string();
        }
        let names: Vec<String> =
            (1..=keys.len()).map(|i| if i == 1 { "key".into() } else { format!("key_{i}") }).collect();
        let captures: Vec<String> = names.iter().zip(keys).map(|(n, k)| format!("{n} = {}", k.at(2))).collect();
        let inside = self.walk_place("state", steps, &names);
        format!(
            "rt::Place{{{root}, [{}](auto& state) -> decltype(auto) {{ return ({inside}); }}}}",
            captures.join(", ")
        )
    }

    fn place_name(&self, p: &Place) -> String {
        match &p.root {
            PlaceRoot::State(s) => self.g.lir.state(*s).info.qualified.clone(),
            PlaceRoot::Local(n) => n.clone(),
        }
    }

    /// The claims of the values around a written place, on what the write made of them.
    fn around(&mut self, p: &Place, root: &str, keys: &[Code], out: &mut String) {
        for (depth, claim) in &p.around {
            let mut at = self.walk_place(root, &p.path[..*depth as usize], &texts(keys));
            if at.contains('(') {
                let name = self.fresh("around");
                let _ = writeln!(out, "const auto& {name} = {at};");
                at = name;
            }
            let holds = self.claim(*claim, &at);
            let what = string_literal(&format!("a write inside {}", self.place_name(p)));
            let _ = writeln!(out, "rt::claim({holds}, {what});");
        }
    }

    /// What finding a place does before the write: inside a local, C++ may look for a key before it has the value.
    /// `rt::Atomic` is handed the value first.
    fn finding(p: &Place) -> Effects {
        let mut fx = Effects::default();
        if matches!(p.root, PlaceRoot::Local(_)) && walk::keys(p).next().is_some() {
            fx.fails.insert("Missing".into());
            fx.stops = p.path.iter().any(|step| matches!(step, PlaceStep::ArrayIndex(_)));
        }
        fx
    }

    /// The value, then the keys, then `conform` of both, then the write, then the claims around it.
    pub fn assign(&mut self, p: &Place, value: &Expr, out: &mut String) {
        let keys: Vec<&Expr> = walk::keys(p).collect();
        let checked = p.asks().filter(|c| self.g.checks(c));
        let key_checked = p.key.as_ref().filter(|c| self.g.checks(c));
        let what = string_literal(&format!("a write to {}", self.place_name(p)));
        let then = Self::finding(p);
        // A value stands inside the write only when no check comes between the two.
        let named = if checked.is_some() || key_checked.is_some() {
            let name = self.fresh("value");
            let _ = writeln!(out, "{} {name} = {};", self.g.ty(&value_ty(p, value)), self.expr_typed(value));
            Some(name)
        } else {
            None
        };
        let (v, mut key_codes) = match &named {
            Some(name) => {
                (format!("std::move({name})"), self.siblings(&keys, None, "key", &then, &Effects::default(), out))
            }
            None => {
                let parts: Vec<&Expr> = std::iter::once(value).chain(keys.iter().copied()).collect();
                let mut codes = self.siblings(&parts, None, "value", &then, &Effects::default(), out);
                (codes.remove(0).at(2), codes)
            }
        };
        if checked.is_some() || key_checked.is_some() || !p.around.is_empty() {
            key_codes = self.named_keys(key_codes, &keys, out);
        }
        if let (Some(d), Some(name)) = (checked, &named)
            && let Some(c) = self.conform(d, name)
        {
            let _ = writeln!(out, "rt::claim({c}, {what});");
        }
        if let (Some(d), Some(key)) = (key_checked, key_codes.last())
            && let Some(c) = self.conform(d, &key.at(16))
        {
            let _ = writeln!(out, "rt::claim({c}, {what});");
        }
        let root = self.root(p);
        let is_state = matches!(p.root, PlaceRoot::State(_));
        let machine = if is_state { self.ctx(self.span) } else { String::new() };
        let write = match (p.path.split_last(), key_codes.split_last()) {
            // The last key is added or replaced: only what is before it must be there.
            (Some((PlaceStep::MapKey(_), before)), Some((key, inner))) => {
                if is_state {
                    format!("{machine}.put({}, {}, {v});", self.state_place(&root, before, inner), key.at(2))
                } else {
                    let map = self.walk_place(&root, before, &texts(inner));
                    format!("{map}.insert_or_assign({}, {v});", key.at(2))
                }
            }
            _ if is_state => format!("{machine}.assign({}, {v});", self.state_place(&root, &p.path, &key_codes)),
            _ => format!("{} = {v};", self.walk_place(&root, &p.path, &texts(&key_codes))),
        };
        let _ = writeln!(out, "{write}");
        self.around(p, &root, &key_codes, out);
    }

    /// The arguments, then the keys, the primitive in place, `conform`, the claims around it.
    fn mutate(&mut self, p: &Place, op: Prim, args: &[Expr], was: Option<&Was>, out: &mut String) {
        let (args, order) = prims::taken(op, args);
        let keys: Vec<&Expr> = walk::keys(p).collect();
        let parts: Vec<&Expr> = args.iter().chain(keys.iter().copied()).collect();
        // The place itself is the first argument.
        let lent = prims::lent(Helper::Op(op)).and_then(|i| i.checked_sub(1));
        let mut codes = self.siblings(&parts, lent, "arg", &Self::finding(p), &Effects::default(), out);
        let mut key_codes = codes.split_off(args.len());
        let checked = p.asks().filter(|c| self.g.checks(c));
        let is_state = matches!(p.root, PlaceRoot::State(_));
        let in_place = prims::in_place(op);
        if checked.is_some() || !p.around.is_empty() || in_place.is_none() {
            key_codes = self.named_keys(key_codes, &keys, out);
        }
        let root = self.root(p);
        let at = self.walk_place(&root, &p.path, &texts(&key_codes));
        let all = texts(&codes).into_iter().chain(order.map(str::to_string)).collect::<Vec<_>>().join(", ");
        let write = match in_place {
            Some(method) if is_state => {
                format!("{}.{method}({}, {all});", self.ctx(self.span), self.state_place(&root, &p.path, &key_codes))
            }
            Some(method) if order.is_some() || matches!(method, "insert" | "erase") => format!("{at}.{method}({all});"),
            Some(method) => format!("rt::{method}({at}, {all});"),
            None => {
                let mut operands = vec![Code::atom(at.clone())];
                operands.extend(codes);
                let made = prims::apply(op, &operands).at(2);
                if is_state {
                    let place = self.state_place(&root, &p.path, &key_codes);
                    format!("{}.assign({place}, {made});", self.ctx(self.span))
                } else {
                    format!("{at} = {made};")
                }
            }
        };
        match was {
            Some(was) => {
                let Declared { mark, name, .. } = self.declare(&was.name);
                let _ = writeln!(out, "{mark}const auto {name} = {write}");
            }
            None => _ = writeln!(out, "{write}"),
        }
        if let Some(c) = checked {
            let mut at = at;
            if !keys.is_empty() {
                let name = self.fresh("place");
                let _ = writeln!(out, "const auto& {name} = {at};");
                at = name;
            }
            if let Some(c) = self.conform(c, &at) {
                let what = string_literal(&format!("a write to {}", self.place_name(p)));
                let _ = writeln!(out, "rt::claim({c}, {what});");
            }
        }
        self.around(p, &root, &key_codes, out);
    }
}

/// A call as a statement: one of a void function is printed as `call, rt::unit` where a value is wanted.
fn without_value(code: &Code) -> &str {
    code.s.strip_suffix(", rt::unit").unwrap_or(&code.s)
}

/// Each code where an argument stands.
fn texts(codes: &[Code]) -> Vec<String> {
    codes.iter().map(|c| c.at(2)).collect()
}

/// The type a written value has: the place's.
fn value_ty(p: &Place, value: &Expr) -> LTy {
    if matches!(value.ty, LTy::Never) { p.ty.clone() } else { value.ty.clone() }
}
