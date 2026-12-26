//! Expressions: which module prints each kind, and the plain ones: literals, names, texts, collections.

use super::known::FROZEN;
use super::number::may_leave;
use super::{Code, prec};
use crate::names::{float_literal, int_literal, string_literal, template_part};
use crate::plan::is_literal;
use spec_lang_emit::Text;
use spec_lang_ir::{ConstId, TypeId};
use spec_lang_lir::node::{Expr, ExprKind, Part};
use spec_lang_lir::pending::{self, UNPRINTED};
use spec_lang_lir::program::TypeDef;
use spec_lang_lir::{LTy, Lir, Prim};

impl Code<'_, '_, '_> {
    pub fn expr(&mut self, e: &Expr) -> Text {
        match &e.kind {
            ExprKind::Unit => Text::atom("null"),
            ExprKind::Bool(b) => Text::atom(b.to_string()),
            ExprKind::Int(n) if e.ty == LTy::Regex => Text::new(self.out.pattern(*n), prec::CALL),
            ExprKind::Int(n) => number(int_literal(*n, &e.ty)),
            ExprKind::Float(x) => number(float_literal(*x)),
            ExprKind::Bytes(b) => {
                self.runtime("byteString", &[string_literal(&b.iter().map(|b| char::from(*b)).collect::<String>())])
            }
            ExprKind::Text(t) => Text::atom(string_literal(t)),
            ExprKind::Interp(parts) => self.interp(parts),
            ExprKind::Local(n) => Text::atom(self.local(n, e.span).0),
            ExprKind::Const(c) => self.constant(*c),
            ExprKind::State(s) => {
                let w = self.world(e.span);
                Text::atom(format!("{w}.{}", self.out.plan.state(*s)))
            }
            ExprKind::Variant { ty, tag } => self.variant(*ty, *tag),
            ExprKind::Some(x) => {
                let x = self.expr(x).s;
                self.runtime("some", &[x])
            }
            ExprKind::None => Text::atom(self.out.rt("none")),
            ExprKind::Construct { ty, tag, args } => self.construct(*ty, *tag, args),
            ExprKind::CallFn { func, args } => {
                let plan = self.out.plan;
                let needs_world = plan.worlds.is_given_to(*func);
                self.call(&plan.lir.func(*func).info, needs_world, args, e.span)
            }
            ExprKind::CallRule { rule, args } => self.call_rule(*rule, args, e),
            ExprKind::Effect { handler, op, args, .. } => {
                let call = self.effect(*handler, *op as usize, args, e.span);
                match self.out.plan.lir.handler(*handler).ops.get(*op as usize) {
                    Some(o) => self.sent(o.kind, o.fails.as_deref(), call, e),
                    None => call,
                }
            }
            ExprKind::EffectRead { handler, op, .. } => self.effect(*handler, *op as usize, &[], e.span),
            ExprKind::Prim { op: Prim::Not, args, .. } => {
                args.first().map_or_else(|| Text::atom(UNPRINTED), |x| self.negation(x))
            }
            ExprKind::Prim { op, args, fits, .. } => {
                let given = self.plain(*op, *fits, args).unwrap_or_else(|| {
                    let texts: Vec<Text> = args.iter().enumerate().map(|(i, a)| self.argument(*op, i, a)).collect();
                    self.prim(*op, &texts, &args.iter().collect::<Vec<_>>())
                });
                if may_leave(*op) { self.held(given, &e.ty) } else { given }
            }
            ExprKind::Lambda(l) => self.lambda(l, e.span),
            ExprKind::CallLambda { callee, args } => self.call_lambda(callee, args),
            ExprKind::Field { recv, ty, index, .. } => {
                let recv = self.expr(recv).at(prec::CALL);
                Text::new(format!("{recv}.{}", self.out.plan.field(*ty, 0, *index as usize)), prec::CALL)
            }
            ExprKind::VariantField { recv, ty, by_tag, .. } => self.variant_field(recv, *ty, by_tag, &e.ty),
            ExprKind::WorldState { recv, state } => {
                let recv = self.expr(recv).at(prec::CALL);
                Text::new(format!("{recv}.{}", self.out.plan.state(*state)), prec::CALL)
            }
            ExprKind::EventArg { recv, name, by_rule } => {
                let recv = self.expr(recv).s;
                let lir = self.out.plan.lir;
                let id = |r: &spec_lang_ir::RuleId| string_literal(&lir.rule(*r).info.qualified);
                let at: Vec<String> =
                    by_rule.iter().filter_map(|(r, i)| i.map(|i| format!("{}: {i}", id(r)))).collect();
                let ty = self.out.type_text(&e.ty);
                let f = self.out.rt("eventArg");
                Text::new(format!("{f}({recv}, {}, {{ {} }}) as {ty}", string_literal(name), at.join(", ")), prec::AS)
            }
            ExprKind::With { recv, ty, changes } => self.with(recv, *ty, changes),
            ExprKind::Is { value, pat } => self.is(value, pat),
            ExprKind::If { cond, then, els } => {
                if let ExprKind::Bool(holds) = cond.kind {
                    return self.expr(if holds { then } else { els });
                }
                let then = self.under(cond, true, |c| c.expr(then));
                let els = self.under(cond, false, |c| c.expr(els));
                conditional(&self.condition(cond), &then, &els)
            }
            ExprKind::Logic { op, left, right } => self.logic(*op, left, right),
            ExprKind::Compare { first, links } => self.compare(first, links),
            ExprKind::Else { value, fallback, unwrap } => self.otherwise(value, fallback, *unwrap),
            ExprKind::Fail { name, args, .. } => self.fail(name, args),
            ExprKind::Match { scrutinee, arms } => self.match_expr(scrutinee, arms, &e.ty),
            ExprKind::Block(b) => self.block_expr(b),
            ExprKind::Hole(h) => self.runtime("hole", &[string_literal(h)]),
            ExprKind::Tuple(xs) => Text::new(format!("[{}]{FROZEN}", self.list(xs)), prec::AS),
            ExprKind::List(xs) => Text::atom(format!("[{}]", self.list(xs))),
            ExprKind::SetOf(xs) => self.set_of(&e.ty, xs),
            ExprKind::MapOf(pairs) => self.map_of(&e.ty, pairs),
            ExprKind::Range { lo, hi, inclusive } => {
                let mut args = vec![self.expr(lo).s, self.expr(hi).s, inclusive.to_string()];
                if lo.ty == LTy::Int {
                    return self.runtime("range", &args);
                }
                args.insert(0, self.out.type_value(&lo.ty));
                self.runtime("rangeOf", &args)
            }
            ExprKind::TryCall(call) => {
                let call = self.thunk(call);
                self.runtime("tryCall", &[call])
            }
            ExprKind::Project { value, path } => self.project(value, path, &e.ty),
            ExprKind::Cast(x) => {
                let x = self.expr(x);
                self.held(x, &e.ty)
            }
            ExprKind::Step { .. }
            | ExprKind::Await { .. }
            | ExprKind::Look { .. }
            | ExprKind::All { .. }
            | ExprKind::Race { .. } => self.task_node(e),
            ExprKind::Engine { op, args } => self.engine_op(*op, args, e),
            ExprKind::Liveness { trace, here, within, pred } => {
                let mut args = vec![self.expr(trace).s];
                args.extend(within.as_ref().map(|limit| self.expr(limit).s));
                args.push(self.expr(pred).at(prec::ARROW));
                args.extend(here.as_ref().map(|here| self.expr(here).s));
                self.runtime(if within.is_some() { "within" } else { "eventually" }, &args)
            }
            ExprKind::Emit { .. }
            | ExprKind::Start { .. }
            | ExprKind::ToData(_)
            | ExprKind::FromData { .. }
            | ExprKind::Iter { .. } => {
                self.out.unsupported(e.span, pending::name(&e.kind));
                Text::atom(UNPRINTED)
            }
        }
    }

    /// A number at its type: one that its machine word does not hold stops the check.
    fn held(&mut self, x: Text, ty: &LTy) -> Text {
        if !matches!(ty, LTy::Word(_) | LTy::Date) {
            return x;
        }
        let ty = self.out.type_value(ty);
        self.runtime("check", &[ty, x.s])
    }

    /// A call of the runtime's function `name`.
    pub fn runtime(&mut self, name: &str, args: &[String]) -> Text {
        Text::new(format!("{}({})", self.out.rt(name), args.join(", ")), prec::CALL)
    }

    /// Expressions in order, with commas between.
    pub fn list(&mut self, xs: &[Expr]) -> String {
        xs.iter().map(|x| self.expr(x).s).collect::<Vec<_>>().join(", ")
    }

    fn constant(&mut self, c: ConstId) -> Text {
        let plan = self.out.plan;
        let decl = plan.lir.constant(c);
        let name = self.out.decl(&decl.info);
        if is_literal(&decl.value) { Text::atom(name) } else { Text::new(format!("{name}()"), prec::CALL) }
    }

    fn interp(&mut self, parts: &[Part]) -> Text {
        if parts.iter().all(|p| matches!(p, Part::Lit(_))) {
            let text: String = parts.iter().map(|p| if let Part::Lit(l) = p { l.as_str() } else { "" }).collect();
            return Text::atom(string_literal(&text));
        }
        let mut out = String::from("`");
        for p in parts {
            match p {
                Part::Lit(l) => out.push_str(&template_part(l)),
                Part::Show(x) => {
                    let value = self.expr(x).s;
                    let shown = match &x.ty {
                        LTy::Text | LTy::Url | LTy::Token | LTy::Int | LTy::Bool => value,
                        LTy::Date => format!("{}.text({value})", self.out.type_value(&x.ty)),
                        t => format!("{}.show({value})", self.out.type_value(t)),
                    };
                    out.push_str(&format!("${{{shown}}}"));
                }
            }
        }
        out.push('`');
        Text::atom(out)
    }

    fn set_of(&mut self, ty: &LTy, xs: &[Expr]) -> Text {
        // Of a `null` the reader makes a `null | undefined` where it goes by the values, so that is written down.
        let (types, of) = match ty {
            LTy::Set(of) if holds_unit(of) => (format!("<{}>", self.out.type_text(of)), self.out.type_value(of)),
            LTy::Set(of) => (String::new(), self.out.type_value(of)),
            _ => (String::new(), self.out.rt("anyType")),
        };
        if xs.is_empty() {
            return self.runtime(&format!("OrdSet.empty{types}"), &[of]);
        }
        let items = format!("[{}]", self.list(xs));
        self.runtime(&format!("OrdSet.of{types}"), &[of, items])
    }

    fn map_of(&mut self, ty: &LTy, pairs: &[(Expr, Expr)]) -> Text {
        let LTy::Map(k, v) = ty else { return self.runtime("OrdMap.empty", &[]) };
        let types = format!("<{}, {}>", self.out.type_text(k), self.out.type_text(v));
        let keys = self.out.type_value(k);
        if pairs.is_empty() {
            return self.runtime(&format!("OrdMap.empty{types}"), &[keys]);
        }
        let entry = |(k, v): &(Expr, Expr)| format!("[{}, {}]", self.expr(k).s, self.expr(v).s);
        let entries: Vec<String> = pairs.iter().map(entry).collect();
        self.runtime(&format!("OrdMap.of{types}"), &[keys, format!("[{}]", entries.join(", "))])
    }
}

fn holds_unit(ty: &LTy) -> bool {
    matches!(ty, LTy::Unit) || ty.inside().into_iter().any(holds_unit)
}

/// A number as written, which may have a sign.
fn number(text: String) -> Text {
    let prec = if text.starts_with('-') { prec::UNARY } else { Text::atom("").prec };
    Text::new(text, prec)
}

/// `cond ? then : els`.
pub(super) fn conditional(cond: &Text, then: &Text, els: &Text) -> Text {
    let above = prec::COND + 1;
    Text::new(format!("{} ? {} : {}", cond.at(above), then.at(above), els.at(prec::COND)), prec::COND)
}

pub(crate) fn variant_name(lir: &Lir, ty: TypeId, tag: u32) -> &str {
    match &lir.ty(ty).def {
        TypeDef::Sum { variants } => variants.get(tag as usize).map_or("", |v| v.name.as_str()),
        TypeDef::Alias { .. } | TypeDef::Record { .. } | TypeDef::RuleSet { .. } | TypeDef::Template => "",
    }
}
