//! Calls and what makes a value: declarations, handlers' operations, function values, constructors, `fail`.

use super::{Code, prec};
use crate::names::string_literal;
use spec_lang_emit::Text;
use spec_lang_ir::{HandlerId, TypeId};
use spec_lang_lir::facts::Effects;
use spec_lang_lir::node::{Expr, Lambda, LambdaBody};
use spec_lang_lir::{Info, LTy, walk};
use spec_lang_syntax::Span;

impl Code<'_, '_, '_> {
    /// Arguments in order, `undefined` for one left out, which takes its default; those left out at the end are not
    /// written.
    pub fn args(&mut self, args: &[Option<Expr>]) -> Vec<String> {
        let given = args.iter().rposition(Option::is_some).map_or(0, |last| last + 1);
        args[..given].iter().map(|a| a.as_ref().map_or_else(|| "undefined".into(), |x| self.expr(x).s)).collect()
    }

    pub(super) fn call(&mut self, callee: &Info, needs_world: bool, args: &[Option<Expr>], span: Span) -> Text {
        let mut all: Vec<String> = Vec::new();
        if needs_world {
            all.push(self.world(span).into());
        }
        all.extend(self.args(args));
        Text::new(format!("{}({})", self.out.decl(callee), all.join(", ")), prec::CALL)
    }

    /// An operation of a library's handler. Every argument is evaluated, then each is checked.
    pub(super) fn effect(&mut self, handler: HandlerId, op: usize, args: &[Expr], span: Span) -> Text {
        let plan = self.out.plan;
        let w = self.world(span);
        let method = format!("{w}.fx.{}.{}", plan.handler(handler), plan.op(handler, op));
        let args = self.list(args);
        let params = plan.lir.handler(handler).ops.get(op).and_then(|o| o.params.as_deref()).unwrap_or(&[]);
        if params.iter().all(|p| plan.facts.check_is_trivial(&p.check)) {
            return Text::new(format!("{method}({args})"), prec::CALL);
        }
        let types: Vec<String> = params.iter().map(|p| self.out.declared_value(&p.check)).collect();
        let checked = self.out.rt("checked");
        Text::new(format!("{method}(...{checked}([{}], [{args}] as const))", types.join(", ")), prec::CALL)
    }

    pub(super) fn call_lambda(&mut self, callee: &Expr, args: &[Expr]) -> Text {
        let facts = &self.out.plan.facts;
        let mut of_args = Effects::default();
        args.iter().for_each(|a| of_args.add(&facts.expr(a)));
        // The arguments come first; JavaScript evaluates the callee before them.
        let in_order = facts.expr(callee).commutes(&of_args);
        let f = self.expr(callee);
        let args = self.list(args);
        if in_order {
            return Text::new(format!("{}({args})", f.at(prec::CALL)), prec::CALL);
        }
        self.runtime("apply", &[format!("[{args}]"), format!("() => {}", f.at(prec::ARROW))])
    }

    /// A function value. It keeps the values its locals had when it was made, so those that change later are copied.
    pub(super) fn lambda(&mut self, l: &Lambda, span: Span) -> Text {
        let mut copies: Vec<(String, String)> = Vec::new();
        for (n, t) in &l.captures {
            if let (name, true) = self.local(n, span) {
                copies.push((name, self.out.type_text(t)));
            }
        }
        self.locals.push();
        let params: Vec<String> = l
            .params
            .iter()
            .map(|(n, t)| {
                let name = if walk::mentions(&l.body, n) { self.bind(n) } else { self.bind_unused(n) };
                format!("{name}: {}", self.out.type_text(t))
            })
            .collect();
        let body = match &l.body {
            LambdaBody::Expr(x) => super::guarded(&self.expr(x).at(prec::ARROW)),
            LambdaBody::Block(b) => format!("{{\n{}\n}}", self.inside(|c| c.tail_block(b))),
        };
        self.locals.pop();
        let made = format!("({}) => {body}", params.join(", "));
        if copies.is_empty() {
            return Text::new(made, prec::ARROW);
        }
        let params: Vec<String> = copies.iter().map(|(n, t)| format!("{n}: {t}")).collect();
        let args: Vec<String> = copies.into_iter().map(|(n, _)| n).collect();
        Text::new(format!("(({}) => {made})({})", params.join(", "), args.join(", ")), prec::CALL)
    }

    pub(super) fn variant(&mut self, ty: TypeId, tag: u32) -> Text {
        self.construct(ty, Some(tag), &[])
    }

    /// `Task.make([...])` or `Status.make("Held", [...])`: defaults and checks are the type's.
    pub(super) fn construct(&mut self, ty: TypeId, tag: Option<u32>, args: &[Option<Expr>]) -> Text {
        let lir = self.out.plan.lir;
        let fields = self.args(args);
        let mut all: Vec<String> =
            tag.into_iter().map(|t| string_literal(super::expr::variant_name(lir, ty, t))).collect();
        if tag.is_none() || !fields.is_empty() {
            all.push(format!("[{}]", fields.join(", ")));
        }
        Text::new(format!("{}.make({})", self.out.type_ref(ty), all.join(", ")), prec::CALL)
    }

    pub(super) fn with(&mut self, recv: &Expr, ty: TypeId, changes: &[(u32, Expr)]) -> Text {
        let recv = self.expr(recv).s;
        let of = self.out.type_ref(ty);
        let plan = self.out.plan;
        let change = |(i, x): &(u32, Expr)| property(plan.field(ty, 0, *i as usize), &self.expr(x).s);
        let changes: Vec<String> = changes.iter().map(change).collect();
        Text::new(format!("{of}.with({recv}, {{ {} }})", changes.join(", ")), prec::CALL)
    }

    /// A field of a sum's value by name. Where some variant has none, the runtime looks.
    pub(super) fn variant_field(&mut self, recv: &Expr, ty: TypeId, by_tag: &[Option<u32>], of: &LTy) -> Text {
        let recv = self.expr(recv);
        let plan = self.out.plan;
        let found = by_tag.iter().enumerate().find_map(|(tag, i)| Some(plan.field(ty, tag, (*i)? as usize)));
        let field = found.unwrap_or("");
        if by_tag.iter().all(Option::is_some) {
            return Text::new(format!("{}.{field}", recv.at(prec::CALL)), prec::CALL);
        }
        let of = self.out.type_text(of);
        self.runtime(&format!("fieldOf<{of}>"), &[recv.s, string_literal(field)])
    }

    pub(super) fn fail(&mut self, name: &str, args: &[Expr]) -> Text {
        let mut all = vec![string_literal(name)];
        if !args.is_empty() {
            all.push(format!("[{}]", self.list(args)));
            let types: Vec<String> = args.iter().map(|a| self.out.type_value(&a.ty)).collect();
            all.push(format!("[{}]", types.join(", ")));
        }
        self.runtime("fail", &all)
    }
}

/// `name: value` in an object, or `name` alone where the value is a variable of that name.
pub(super) fn property(name: &str, value: &str) -> String {
    if name == value { name.to_string() } else { format!("{name}: {value}") }
}
