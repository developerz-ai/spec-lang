//! `E-TYPE-MISMATCH` for a statement that does nothing: it gives a value, nobody takes it, and nobody can tell that it
//! ran. It writes nothing, has no effect in the world and does not end in a failure.

use crate::effects::{Effects, direct};
use crate::fails::Fails;
use spec_lang_diag::Diag;
use spec_lang_ir::visit::{exprs_of, walk_expr, walk_stmts_in_block, walk_stmts_in_expr};
use spec_lang_ir::{AtomicOp, CmpOp, DeclInfo, DeclRef, Expr, ExprKind, PlaceRoot, Program, Stmt, StmtKind};
use spec_lang_syntax::Span;
use spec_lang_types::{Type, Typed};
use std::collections::BTreeSet;

/// What the fns and the rules of a program do that somebody can tell.
pub(crate) struct Acts<'p> {
    pub(crate) p: &'p Program,
    pub(crate) typed: &'p Typed,
    pub(crate) fns: &'p [Effects],
    pub(crate) rules: &'p [Effects],
    pub(crate) fails: &'p Fails<'p>,
}

/// Every statement that does nothing, but in the declarations that `told` has an error for: their types are not sure.
pub(crate) fn check_dropped(acts: &Acts<'_>, told: &[Diag]) -> Vec<Diag> {
    let p = acts.p;
    let told: BTreeSet<&str> = told.iter().filter_map(|d| d.decl.as_deref()).collect();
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
    /// Whether somebody can tell that `e` ran.
    pub(crate) fn acts(&self, e: &'p Expr) -> bool {
        let own = direct(self.p, &[e]);
        let mut writes = false;
        walk_expr(self.p, e, &mut |x| {
            writes |= matches!(&x.kind, ExprKind::Atomic { op, .. } if *op != AtomicOp::Load);
        });
        let (mut set, mut own_locals, mut asks) = (BTreeSet::new(), BTreeSet::new(), false);
        walk_stmts_in_expr(self.p, e, &mut |s| match &s.kind {
            StmtKind::Let { name, .. } => _ = own_locals.insert(name),
            StmtKind::Assign { place, .. } | StmtKind::Mutate { place, .. } => {
                set.extend(if let PlaceRoot::Local { name, .. } = &place.root { Some(name) } else { None });
            }
            StmtKind::MemberCall { .. } | StmtKind::Assert(_) | StmtKind::Expect { .. } => asks = true,
            _ => {}
        });
        asks || writes
            || !set.is_subset(&own_locals)
            || self.fails.can(&self.fails.look(&[e]))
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
        // `0 | 1 => value;`: the last side has the value behind it.
        _ if arm.hi < value.span.lo => {}
        _ => out.push(Given { value, whole: Span { lo: value.span.lo, ..arm }, without: "{}" }),
    }
}

pub(crate) fn changes(e: &Effects) -> bool {
    !e.writes.is_empty()
        || !e.emits.is_empty()
        || !e.devices.is_empty()
        || e.world.iter().any(|label| !label.ends_with(".read"))
}

/// Whether a Bool is said about something, and is not the reply of a call.
fn says(e: &Expr) -> bool {
    matches!(
        e.kind,
        ExprKind::Compare(..) | ExprKind::Binary(..) | ExprKind::Unary(..) | ExprKind::Is { .. } | ExprKind::Bool(_)
    )
}
