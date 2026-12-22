//! `E-TYPE-MISMATCH` for a statement that does nothing: it gives a value, nobody takes it, and nobody can tell that it
//! ran. It writes nothing, has no effect in the world and does not end in a failure.

use crate::effects::{Effects, checked, direct};
use spec_lang_diag::Diag;
use spec_lang_ir::visit::{exprs_of, walk_expr, walk_stmts_in_block, walk_stmts_in_expr};
use spec_lang_ir::{
    BinOp, Body, Callee, CmpOp, DeclInfo, DeclRef, Expr, ExprKind, Param, PlaceRoot, Program, Stmt, StmtKind,
};
use spec_lang_syntax::Span;
use spec_lang_types::{Member, Type, Typed};
use std::collections::BTreeSet;

/// What the fns and the rules of a program do that somebody can tell.
struct Acts<'p> {
    p: &'p Program,
    typed: &'p Typed,
    fns: &'p [Effects],
    rules: &'p [Effects],
    /// Whether a call can end in a failure, or in a hole: the fns, then the rules.
    ends: Vec<bool>,
}

/// How expressions can end beside their value, by themselves; and the calls whose failures nothing in them handles.
#[derive(Default)]
struct Ends {
    fails: bool,
    calls: Vec<usize>,
}

/// Every statement that does nothing, but in the declarations that `told` has an error for: their types are not sure.
pub(crate) fn check_dropped(
    p: &Program,
    typed: &Typed,
    fns: &[Effects],
    rules: &[Effects],
    told: &[Diag],
) -> Vec<Diag> {
    let told: BTreeSet<&str> = told.iter().filter_map(|d| d.decl.as_deref()).collect();
    let acts = Acts::of(p, typed, fns, rules);
    let mut out = Vec::new();
    for d in p.own() {
        let decl = p.qualified(p.info(d));
        if told.contains(decl.as_str()) {
            continue;
        }
        let mut stmts = Vec::new();
        exprs_of(p, d).into_iter().for_each(|e| walk_stmts_in_expr(p, e, &mut |s| stmts.push(s)));
        if let DeclRef::Test(t) = d {
            walk_stmts_in_block(p, &p.test(t).body, &mut |s| stmts.push(s));
        }
        let vars = stmts.iter().filter_map(|s| match &s.kind {
            StmtKind::Let { name, mutable: true, .. } => Some(name.as_str()),
            _ => None,
        });
        let vars: BTreeSet<&str> = vars.collect();
        let mut given = Vec::new();
        stmts.iter().for_each(|s| values(s, &mut given));
        let found = given.iter().filter_map(|g| acts.nothing(g, d, &vars));
        out.extend(found.map(|x| x.with_decl(decl.clone())));
    }
    out
}

impl<'p> Acts<'p> {
    fn of(p: &'p Program, typed: &'p Typed, fns: &'p [Effects], rules: &'p [Effects]) -> Self {
        let mut acts = Acts { p, typed, fns, rules, ends: Vec::new() };
        let body = |body: &Body, fails: bool| match body {
            Body::Foreign(_) | Body::Native(_) => fails,
            Body::Declared => true,
            Body::Define(_) | Body::Machine(_) => false,
        };
        let fns = p.fns.iter().map(|f| {
            let mut ends = acts.look(&run(&f.params, &f.body, checked(&[], &f.access, &f.pre, &f.post)));
            ends.fails |= body(&f.body, !f.fails.is_empty()) || !f.access.is_empty();
            ends
        });
        let rules = p.rules.iter().map(|r| {
            let mut ends = acts.look(&run(&r.params, &r.body, checked(&[], &[], &r.pre, &r.post)));
            let refuses = !r.access.is_empty() || !r.guards.is_empty() || !r.entry_moves.is_empty();
            ends.fails |= body(&r.body, !r.fails.is_empty()) || refuses || r.idempotent.is_some();
            ends
        });
        let all: Vec<Ends> = fns.chain(rules).collect();
        let mut callers = vec![Vec::new(); all.len()];
        for (i, e) in all.iter().enumerate() {
            e.calls.iter().for_each(|c| callers[*c].push(i));
        }
        let mut ends: Vec<bool> = all.iter().map(|e| e.fails).collect();
        let mut todo: Vec<usize> = (0..all.len()).filter(|i| ends[*i]).collect();
        while let Some(i) = todo.pop() {
            for c in &callers[i] {
                if !std::mem::replace(&mut ends[*c], true) {
                    todo.push(*c);
                }
            }
        }
        acts.ends = ends;
        acts
    }

    fn look(&self, exprs: &[&Expr]) -> Ends {
        let mut out = Ends::default();
        for x in exprs {
            // The walk comes by the parts of an expression right behind it, so one span is enough to know them by.
            let mut handled: Option<Span> = None;
            walk_expr(self.p, x, &mut |x| {
                if let ExprKind::Hole { .. } = x.kind {
                    out.fails = true;
                }
                if handled.is_some_and(|h| h.file == x.span.file && h.lo <= x.span.lo && x.span.hi <= h.hi) {
                    return;
                }
                match &x.kind {
                    ExprKind::Else { value, .. } | ExprKind::TryCall(value) => handled = Some(value.span),
                    ExprKind::Call { callee: Callee::Fn(f), .. } => out.calls.push(f.index()),
                    ExprKind::Call { callee: Callee::Rule(r), .. } => out.calls.push(self.p.fns.len() + r.index()),
                    _ => out.fails |= self.can_fail(x),
                }
            });
        }
        out
    }

    /// Whether `x` can end in a failure by itself.
    fn can_fail(&self, x: &Expr) -> bool {
        match &x.kind {
            ExprKind::Fail(_) | ExprKind::Index { .. } => true,
            // Which function it is, nobody knows.
            ExprKind::CallValue { .. } | ExprKind::Call { callee: Callee::OnType(..), .. } => true,
            ExprKind::Binary(BinOp::Div | BinOp::Mod, _, by) => !matches!(by.kind, ExprKind::Int(n) if n != 0),
            ExprKind::Method { name, .. } | ExprKind::Prop { name, .. } => {
                let Some(Member::Core(head)) = self.typed.member(x) else { return false };
                self.p.core.members.get(*head, name).is_some_and(|sig| !sig.fails.is_empty())
            }
            _ => false,
        }
    }

    /// Whether somebody can tell that `e` ran.
    fn acts(&self, e: &Expr) -> bool {
        let own = direct(self.p, &[e]);
        let ends = self.look(&[e]);
        let (mut set, mut own_locals, mut asks) = (BTreeSet::new(), BTreeSet::new(), false);
        walk_stmts_in_expr(self.p, e, &mut |s| match &s.kind {
            StmtKind::Let { name, .. } => _ = own_locals.insert(name),
            StmtKind::Assign { place, .. } | StmtKind::Mutate { place, .. } => {
                set.extend(if let PlaceRoot::Local { name, .. } = &place.root { Some(name) } else { None });
            }
            StmtKind::MemberCall { .. } | StmtKind::Assert(_) | StmtKind::Expect { .. } => asks = true,
            _ => {}
        });
        asks || !set.is_subset(&own_locals)
            || ends.fails
            || ends.calls.iter().any(|c| self.ends[*c])
            || changes(&own)
            || own.fns.iter().any(|f| changes(&self.fns[f.index()]))
            || own.rules.iter().any(|r| changes(&self.rules[r.index()]))
    }

    /// What is wrong with a statement of `d` that does nothing. A comparison, and a changed copy of what `d` may write,
    /// is never what somebody meant, also where a part of it can fail.
    fn nothing(&self, given: &Given<'p>, d: DeclRef, vars: &BTreeSet<&str>) -> Option<Diag> {
        let e = given.value;
        let t = self.typed.ty(e)?;
        if matches!(t, Type::Unit | Type::Never | Type::Error) || matches!(e.kind, ExprKind::Hole { .. }) {
            return None;
        }
        let holds = matches!(d, DeclRef::Test(_) | DeclRef::Law(_));
        let says = *t == Type::Bool && (says(e) || holds && matches!(e.kind, ExprKind::Method { .. }));
        let copied = self.copied(e, d, vars);
        let acts = self.acts(e);
        if acts && !says && copied.is_none() {
            return None;
        }
        let text = |of: &Expr| self.p.snippet(of.span);
        let what =
            if says { "this says something and nothing asks whether it holds" } else { "nothing uses this value" };
        let found = Diag::error("E-TYPE-MISMATCH", e.span, what)
            .with_expected("a statement that writes, has an effect or can fail", t.text(self.p));
        Some(if holds && says {
            found.with_edit(e.span, format!("assert {}", text(e)))
        } else if let ExprKind::Compare(place, rest) = &e.kind
            && let [(CmpOp::Eq, value)] = rest.as_slice()
            && self.may_write(place, d, vars)
        {
            found.with_note("`==` compares, `=` writes").with_edit(e.span, format!("{} = {}", text(place), text(value)))
        } else if let Some(place) = copied {
            let place = text(place);
            found
                .with_note(format!("it gives another value and leaves `{place}` as it is"))
                .with_edit(e.span, format!("{place} = {}", text(e)))
        } else if acts {
            found
        } else {
            found.with_edit(given.whole, given.without)
        })
    }

    /// The place that somebody who writes `order.sort();` thinks is changed: one that `d` may write, of the type that
    /// `e` gives.
    fn copied(&self, e: &'p Expr, d: DeclRef, vars: &BTreeSet<&str>) -> Option<&'p Expr> {
        let (ExprKind::Method { recv, .. } | ExprKind::With { recv, .. }) = &e.kind else { return None };
        (self.may_write(recv, d, vars) && self.typed.ty(recv) == self.typed.ty(e)).then_some(&**recv)
    }

    /// Whether `place` is one, and `d` may write it.
    fn may_write(&self, place: &Expr, d: DeclRef, vars: &BTreeSet<&str>) -> bool {
        let mut root = place;
        while let ExprKind::Prop { recv, .. } | ExprKind::Index { recv, .. } = &root.kind {
            root = recv;
        }
        match &root.kind {
            ExprKind::State(s) => {
                let owner: &DeclInfo = &self.p.state(*s).info;
                matches!(d, DeclRef::Rule(_)) && owner.module == self.p.info(d).module
            }
            ExprKind::Local(name) => vars.contains(name.as_str()),
            _ => false,
        }
    }
}

/// A value that a statement gives, and what stands in the place of the statement without it.
struct Given<'p> {
    value: &'p Expr,
    whole: Span,
    without: &'static str,
}

/// The values that `s` gives to nobody: its own, or that of each arm of a `match`. An arm keeps an empty block.
fn values<'p>(s: &'p Stmt, out: &mut Vec<Given<'p>>) {
    match &s.kind {
        StmtKind::Expr(value) => match &value.kind {
            ExprKind::Match { arms, .. } => arms.iter().for_each(|a| of_arm(&a.value, a.span, out)),
            // The value of an arm, which its `match` comes by.
            _ if s.span == value.span => {}
            _ => out.push(Given { value, whole: s.span, without: "" }),
        },
        StmtKind::Match { arms, .. } => {
            for a in arms {
                if let [Stmt { kind: StmtKind::Expr(value), span }] = a.body.stmts.as_slice()
                    && *span == value.span
                {
                    of_arm(value, a.span, out);
                }
            }
        }
        _ => {}
    }
}

/// `value` of `pattern => value;`, which is `arm`.
fn of_arm<'p>(value: &'p Expr, arm: Span, out: &mut Vec<Given<'p>>) {
    match &value.kind {
        ExprKind::Match { arms, .. } => arms.iter().for_each(|a| of_arm(&a.value, a.span, out)),
        _ => out.push(Given { value, whole: Span { lo: value.span.lo, ..arm }, without: "{}" }),
    }
}

/// What a call of a declaration runs.
fn run<'a>(params: &'a [Param], body: &'a Body, checked: Vec<&'a Expr>) -> Vec<&'a Expr> {
    params.iter().filter_map(|x| x.default.as_ref()).chain(body.expr()).chain(checked).collect()
}

fn changes(e: &Effects) -> bool {
    !e.writes.is_empty()
        || !e.emits.is_empty()
        || !e.unknown.is_empty()
        || e.world.iter().any(|label| !label.ends_with(".read"))
}

/// Whether a Bool is said about something, and is not the reply of a call.
fn says(e: &Expr) -> bool {
    matches!(
        e.kind,
        ExprKind::Compare(..) | ExprKind::Binary(..) | ExprKind::Unary(..) | ExprKind::Is { .. } | ExprKind::Bool(_)
    )
}
