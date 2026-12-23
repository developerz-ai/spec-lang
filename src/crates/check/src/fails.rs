//! What each `fn` and `rule` can fail with, and `E-FAIL-UNDECLARED` for a `pub` one that does not say it.

use crate::effects::checked;
use crate::flows::refusals;
use spec_lang_diag::Diag;
use spec_lang_ir::num::Ratio;
use spec_lang_ir::visit::walk_expr;
use spec_lang_ir::{BinOp, Body, Callee, CoreHead, DeclInfo, ErrorRef, Expr, ExprKind, Guard, Over, Param, Program};
use spec_lang_syntax::Span;
use spec_lang_types::{Member, Type, Typed};
use std::collections::BTreeSet;

/// How expressions can end beside their value, and the calls in them whose failures nothing there handles.
#[derive(Default)]
pub(crate) struct Ends<'p> {
    names: BTreeSet<&'p str>,
    /// In a hole, or as a function does that nobody knows here.
    open: bool,
    /// Places in [`Fails::of`].
    calls: Vec<usize>,
}

pub(crate) struct Fails<'p> {
    p: &'p Program,
    typed: &'p Typed,
    /// What a call can end with, all that it calls included: the fns, then the rules.
    of: Vec<Ends<'p>>,
    /// What the edges of a flow can refuse of what each rule writes itself. It says so on the flow, as guards do.
    moves: Vec<BTreeSet<&'static str>>,
}

impl<'p> Fails<'p> {
    pub(crate) fn of(p: &'p Program, typed: &'p Typed) -> Self {
        let mut fails = Fails { p, typed, of: Vec::new(), moves: refusals(p) };
        let mut of: Vec<Ends<'p>> =
            p.fns.iter().map(|f| fails.own(&f.body, fails.of_fn(f), &[&f.access], &f.fails)).collect();
        of.extend(p.rules.iter().zip(&fails.moves).map(|(r, moves)| {
            let mut ends = fails.own(&r.body, fails.of_rule(r), &[&r.access, &r.guards], &r.fails);
            ends.names.extend(r.idempotent.iter().filter(|key| !is_whole_call(key, &r.params)).map(|_| "KeyReused"));
            ends.names.extend(r.budget.within.iter().filter(|w| w.over == Over::Refuse).map(|_| "Overrun"));
            ends.names.extend(moves);
            ends
        }));
        let mut callers = vec![Vec::new(); of.len()];
        for (i, e) in of.iter().enumerate() {
            e.calls.iter().for_each(|c| callers[*c].push(i));
        }
        let mut todo: Vec<usize> = (0..of.len()).filter(|i| of[*i].open || !of[*i].names.is_empty()).collect();
        while let Some(i) = todo.pop() {
            let (names, open) = (of[i].names.clone(), of[i].open);
            for c in &callers[i] {
                let caller = &mut of[*c];
                let before = (caller.names.len(), caller.open);
                caller.names.extend(&names);
                caller.open |= open;
                if before != (caller.names.len(), caller.open) {
                    todo.push(*c);
                }
            }
        }
        fails.of = of;
        fails
    }

    /// What a declaration with this body ends with by itself: `ends`, and what its notes say.
    fn own(&self, body: &Body, mut ends: Ends<'p>, guards: &[&'p Vec<Guard>], says: &'p [ErrorRef]) -> Ends<'p> {
        ends.open |= matches!(body, Body::Declared);
        ends.names.extend(guards.iter().flat_map(|g| g.iter()).map(|g| g.error.error.name.as_str()));
        ends.names.extend(says.iter().map(|e| e.name.as_str()));
        ends
    }

    /// What the body of a `fn` ends with, its access refusals aside.
    fn of_fn(&self, f: &'p spec_lang_ir::FnDecl) -> Ends<'p> {
        self.look(&run(&f.params, &f.body, checked(&[], &[], &f.pre, &f.post)))
    }

    /// What the body of a rule ends with, its guards aside: a condition that fails gives the error of its guard.
    fn of_rule(&self, r: &'p spec_lang_ir::RuleDecl) -> Ends<'p> {
        self.look(&run(&r.params, &r.body, checked(&[], &[], &r.pre, &r.post)))
    }

    pub(crate) fn look(&self, exprs: &[&'p Expr]) -> Ends<'p> {
        let mut out = Ends::default();
        for x in exprs {
            // The walk comes by the parts of an expression right behind it, so one span is enough to know them by.
            let mut handled: Option<Span> = None;
            walk_expr(self.p, x, &mut |x| {
                out.open |= matches!(x.kind, ExprKind::Hole { .. });
                if handled.is_some_and(|h| h.file == x.span.file && h.lo <= x.span.lo && x.span.hi <= h.hi) {
                    return;
                }
                match &x.kind {
                    ExprKind::Else { value, .. } | ExprKind::TryCall(value) | ExprKind::Premise(value) => {
                        handled = Some(value.span);
                    }
                    ExprKind::Call { callee: Callee::Fn(f), .. } => out.calls.push(f.index()),
                    ExprKind::Call { callee: Callee::Rule(r), .. } => out.calls.push(self.p.fns.len() + r.index()),
                    ExprKind::CallValue { .. } => out.open = true,
                    _ => self.failures(x, &mut out.names),
                }
            });
        }
        out
    }

    /// What `x` can fail with by itself.
    fn failures(&self, x: &'p Expr, out: &mut BTreeSet<&'p str>) {
        match &x.kind {
            ExprKind::Fail(f) => _ = out.insert(&f.error.name),
            ExprKind::Index { .. } => _ = out.insert("Missing"),
            ExprKind::Race { timeout: Some(_), .. } => _ = out.insert("Timeout"),
            ExprKind::Call { callee: Callee::Effect(e), .. } | ExprKind::EffectRead(e) => {
                out.extend(self.p.effect_op(*e).and_then(|op| op.fails.as_deref()));
            }
            ExprKind::Call { callee: Callee::OnType(_, on), .. } => {
                let sig = self.p.core.members.get(CoreHead::Word, on.name());
                out.extend(sig.into_iter().flat_map(|sig| &sig.fails).map(String::as_str));
            }
            ExprKind::Binary(op, a, b) => out.extend(self.of_numbers(*op, a, b)),
            ExprKind::Method { name, .. } | ExprKind::Prop { name, .. } => {
                let Some(Member::Core(head)) = self.typed.member(x) else { return };
                let divides = matches!(&x.kind, ExprKind::Method { args, .. } if args.first().is_some_and(|a| self.is_divisor(&a.value)));
                let sig = self.p.core.members.get(*head, name);
                let names = sig.into_iter().flat_map(|sig| &sig.fails).map(String::as_str);
                out.extend(names.filter(|name| !(divides && *name == "DivByZero")));
            }
            _ => {}
        }
    }

    /// A constant that is not 0, by its number or by its name.
    fn is_divisor(&self, by: &Expr) -> bool {
        match by.kind {
            ExprKind::Int(n) => n != 0,
            ExprKind::Num(ref n) => n.ratio().is_ok_and(|n| n != Ratio::ZERO),
            ExprKind::Const(c) => self.is_divisor(&self.p.constant(c).value),
            _ => false,
        }
    }

    /// How `a op b` fails. A `Float` has an answer for everything, so only exact numbers can be without one.
    fn of_numbers(&self, op: BinOp, a: &Expr, b: &Expr) -> Option<&'static str> {
        let is = |e: &Expr, kind: fn(&Type) -> bool| self.typed.ty(e).is_some_and(kind);
        let (exact, float) = (|t: &Type| matches!(t, Type::Decimal(..)), |t: &Type| matches!(t, Type::Float(_)));
        match op {
            BinOp::Mod if !self.is_divisor(b) => Some("DivByZero"),
            BinOp::Div if is(a, exact) && !self.is_divisor(b) => Some("DivByZero"),
            BinOp::Mul if is(a, exact) && is(b, float) || is(a, float) && is(b, exact) => Some("NotFinite"),
            _ => None,
        }
    }

    /// Whether something in `ends`, or a call it makes, can fail or be a hole.
    pub(crate) fn can(&self, ends: &Ends<'p>) -> bool {
        let fails = |e: &Ends<'p>| e.open || !e.names.is_empty();
        fails(ends) || ends.calls.iter().any(|c| fails(&self.of[*c]))
    }

    /// `E-FAIL-UNDECLARED`. `Missing` owes nothing: an index in the body says it, as the edges of a flow say what they
    /// refuse (`docs/idea/01-language-card.md`).
    pub(crate) fn undeclared(&self) -> Vec<Diag> {
        let p = self.p;
        let fns = p.fns.iter().filter(|f| f.info.is_pub && !p.is_core(&f.info));
        let fns = fns.map(|f| (&f.info, self.of_fn(f), vec![&f.access], &f.fails));
        let rules = p.rules.iter().filter(|r| r.info.is_pub && !p.is_core(&r.info));
        let rules = rules.map(|r| (&r.info, self.of_rule(r), vec![&r.access, &r.guards], &r.fails));
        fns.chain(rules).filter_map(|(info, ends, guards, says)| self.unsaid(info, &ends, &guards, says)).collect()
    }

    /// `W-LINT-FAIL-UNUSED`: an error that `@fails` names and the body cannot give.
    pub(crate) fn unused(&self) -> Vec<Diag> {
        let p = self.p;
        let fns = p.fns.iter().filter(|f| !p.is_core(&f.info) && f.body.expr().is_some());
        let fns = fns.map(|f| (&f.info, self.of_fn(f), &f.fails));
        let rules = p.rules.iter().zip(&self.moves).filter(|(r, _)| !p.is_core(&r.info) && r.body.expr().is_some());
        let rules = rules.map(|(r, moves)| {
            let mut ends = self.of_rule(r);
            ends.names.extend(moves);
            (&r.info, ends, &r.fails)
        });
        let mut out = Vec::new();
        for (info, ends, says) in fns.chain(rules).filter(|(.., says)| !says.is_empty()) {
            let called = || ends.calls.iter().map(|c| &self.of[*c]);
            if ends.open || called().any(|e| e.open) {
                continue;
            }
            let gives = |name: &str| ends.names.contains(name) || called().any(|e| e.names.contains(name));
            out.extend(says.iter().filter(|e| !gives(&e.name)).map(|e| {
                let what = format!("`@fails` names `{}`, which the body never gives", e.name);
                Diag::warning("W-LINT-FAIL-UNUSED", e.span, what).with_decl(p.qualified(info))
            }));
        }
        out
    }

    fn unsaid(&self, info: &DeclInfo, ends: &Ends<'p>, guards: &[&Vec<Guard>], says: &[ErrorRef]) -> Option<Diag> {
        let said: BTreeSet<&str> = guards
            .iter()
            .flat_map(|g| g.iter())
            .map(|g| g.error.error.name.as_str())
            .chain(says.iter().map(|e| e.name.as_str()))
            .chain(["Missing"])
            .collect();
        let through = |name: &str| ends.calls.iter().find(|c| self.of[**c].names.contains(name));
        let called = ends.calls.iter().flat_map(|c| &self.of[*c].names);
        let names: BTreeSet<&str> = ends.names.iter().chain(called).copied().filter(|n| !said.contains(n)).collect();
        let first = *names.first()?;
        let list = names.iter().copied().collect::<Vec<_>>().join(", ");
        let all = says.iter().map(|e| e.name.as_str()).chain(names.iter().copied()).collect::<Vec<_>>().join(", ");
        let found =
            Diag::error("E-FAIL-UNDECLARED", info.name_span, format!("it can fail with {list} and does not say so"))
                .with_decl(self.p.qualified(info))
                .with_expected(
                    format!("@fails({all})"),
                    if says.is_empty() { "no `@fails`" } else { "a shorter list" },
                );
        let found = match says.last() {
            Some(last) => found.with_edit(Span { lo: last.span.hi, ..last.span }, format!(", {list}")),
            None => found.with_edit(Span { hi: info.span.lo, ..info.span }, format!("@fails({all})\n")),
        };
        Some(match through(first) {
            Some(c) => found.with_note(format!("`{first}` comes from `{}`", self.p.qualified(self.info(*c)))),
            None => found,
        })
    }

    fn info(&self, at: usize) -> &'p DeclInfo {
        match self.p.fns.get(at) {
            Some(f) => &f.info,
            None => &self.p.rules[at - self.p.fns.len()].info,
        }
    }
}

/// Whether the key of `@idempotent` has every parameter in it, so that no other call can come with the same one.
fn is_whole_call(key: &Expr, params: &[Param]) -> bool {
    let parts = if let ExprKind::Tuple(parts) = &key.kind { parts.as_slice() } else { std::slice::from_ref(key) };
    params.iter().all(|x| parts.iter().any(|k| matches!(&k.kind, ExprKind::Local(name) if *name == x.name)))
}

/// What a call of a declaration runs.
fn run<'a>(params: &'a [Param], body: &'a Body, checked: Vec<&'a Expr>) -> Vec<&'a Expr> {
    params.iter().filter_map(|x| x.default.as_ref()).chain(body.expr()).chain(checked).collect()
}
