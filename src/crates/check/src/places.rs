//! Places that a call is lent (`docs/idea/30-type-rules.md`, section 7): each stands where a parameter takes one, and
//! two of one call are never the same place while one of them is changed.

use crate::effects::Effects;
use spec_lang_diag::Diag;
use spec_lang_ir::visit::{exprs_of, walk_block, walk_expr};
use spec_lang_ir::*;
use spec_lang_types::{Member, Typed};
use std::collections::BTreeSet;

/// `rules` are the effects of each rule, all it calls included.
pub(crate) fn check_places(p: &Program, typed: &Typed, rules: &[Effects]) -> Vec<Diag> {
    let mut out = Vec::new();
    for d in p.own() {
        let mut found = Vec::new();
        let calls_rules = matches!(d, DeclRef::Rule(_) | DeclRef::Test(_));
        let mut one = |e: &Expr| {
            if let ExprKind::Call { callee: Callee::Rule(_), .. } = e.kind
                && !calls_rules
            {
                found.push(Diag::error("E-EFFECT-KIND", e.span, "a rule is called only from a rule or a test"));
            }
            found.extend(arguments(p, rules, e));
        };
        exprs_of(p, d).into_iter().for_each(|e| walk_expr(p, e, &mut one));
        if let DeclRef::Test(t) = d {
            walk_block(p, &p.test(t).body, &mut one);
        }
        found.extend(atomic(p, typed, d));
        found.extend(from_outside(p, d));
        out.extend(found.into_iter().map(|e| e.with_decl(p.qualified(p.info(d)))));
    }
    out
}

/// Whether the device lets `e` do that to its register.
fn accessed(p: &Program, e: &Expr, register: Option<&Register>, op: DevOp) -> Option<Diag> {
    let what = match (register?.access, op) {
        (RegisterAccess::ReadOnly, DevOp::Write) => "the register is `@ro`: the device changes it, and nobody else",
        (RegisterAccess::WriteOnly, DevOp::Read) => "the register is `@wo`: what stands there is not what was written",
        _ => return None,
    };
    Some(Diag::error("E-PLACE-ASSIGN", e.span, format!("`{}`: {what}", p.snippet(e.span))))
}

/// Whether `e` is a state, a local or a part of one.
fn is_place(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::State(_) | ExprKind::Local(_) => true,
        ExprKind::Prop { recv, .. } | ExprKind::Index { recv, .. } => is_place(recv),
        _ => false,
    }
}

/// What only a `machine` body of `d` may do: atomic operations, on a place that others see, in an order the access has;
/// and accesses of registers.
fn atomic(p: &Program, typed: &Typed, d: DeclRef) -> Vec<Diag> {
    let (params, body) = match d {
        DeclRef::Fn(f) => (&p.func(f).params[..], Some(&p.func(f).body)),
        DeclRef::Rule(r) => (&p.rule(r).params[..], Some(&p.rule(r).body)),
        _ => (&[][..], None),
    };
    let mut machine = BTreeSet::new();
    if let Some(Body::Machine(e)) = body {
        walk_expr(p, e, &mut |x| _ = machine.insert(x.id));
    }
    let mut out = Vec::new();
    let mut one = |e: &Expr| {
        if let ExprKind::Device { device, field, op, .. } = &e.kind {
            out.extend(accessed(p, e, p.device(*device).registers.get(*field as usize), *op));
            if !machine.contains(&e.id) {
                let what = "a register is accessed in a `machine` body: `rule rx() = machine { .. }`";
                out.push(Diag::error("E-ALTITUDE", e.span, what));
            }
            return;
        }
        let ExprKind::Atomic { place, op, order, .. } = &e.kind else {
            if let ExprKind::Method { recv, name, .. } = &e.kind
                && typed.member(e) == Some(&Member::Core(CoreHead::Atomic))
                && !is_place(recv)
            {
                let what = format!("`{name}` changes or reads a place, and this is a value");
                out.push(Diag::error("E-PLACE-ASSIGN", recv.span, what));
            }
            return;
        };
        let wrong = |code, at, what: &str| Diag::error(code, at, what);
        if !machine.contains(&e.id) {
            let what = "an atomic operation is for a `machine` body: `rule push(..) = machine { .. }`";
            out.push(wrong("E-ALTITUDE", e.span, what));
        }
        if let PlaceRoot::Local { name, .. } = &place.root {
            let mode = params.iter().find(|x| x.name == *name).map(|x| x.mode);
            match (mode, op) {
                (Some(Mode::Mut), _) | (Some(Mode::Ref), AtomicOp::Load) => {}
                (Some(Mode::Ref), _) => {
                    let what = format!("`{name}` is lent to be read: only `mut` lets it change");
                    out.push(wrong("E-PLACE-ASSIGN", place.span, &what));
                }
                _ => {
                    let what =
                        format!("nobody else sees `{name}`: an atomic is of a `state`, or of a place that is lent");
                    out.push(wrong("E-PLACE-ASSIGN", place.span, &what));
                }
            }
        }
        let right = match (op, order) {
            (AtomicOp::Load, Order::Release) => Some("a read is `relaxed`, `acquire` or `seq`"),
            (AtomicOp::Store, Order::Acquire) => Some("a write is `relaxed`, `release` or `seq`"),
            _ => None,
        };
        out.extend(right.map(|what| wrong("E-TYPE-MISMATCH", e.span, what)));
    };
    exprs_of(p, d).into_iter().for_each(|e| walk_expr(p, e, &mut one));
    if let DeclRef::Test(t) = d {
        walk_block(p, &p.test(t).body, &mut one);
    }
    out
}

/// The arguments of a call, each against how its parameter takes it.
fn arguments(p: &Program, rules: &[Effects], e: &Expr) -> Vec<Diag> {
    let mut out = Vec::new();
    match &e.kind {
        ExprKind::Call { callee, args, .. } => {
            let (params, effects) = match callee {
                Callee::Fn(f) => (&p.func(*f).params[..], None),
                Callee::Rule(r) => (&p.rule(*r).params[..], rules.get(r.index())),
                _ => (&[][..], None),
            };
            let mut lent: Vec<(bool, &Place)> = Vec::new();
            for (i, a) in args.iter().enumerate() {
                let Some(a) = a else { continue };
                let mode = params.get(i).map_or(Mode::Val, |x| x.mode);
                out.extend(taken(p, params.get(i), mode, a));
                if let ExprKind::Borrow { mutable, place } = &a.kind {
                    let other = lent.iter().find(|(changes, q)| (*changes || *mutable) && overlap(p, q, place));
                    if let Some((_, q)) = other {
                        out.push(alias(p, a, &format!("`{}`", p.snippet(q.span))));
                    }
                    if let (PlaceRoot::State(s), Some(fx)) = (&place.root, effects)
                        && (fx.writes.contains(s) || *mutable && fx.reads.contains(s))
                    {
                        out.push(alias(p, a, "the state itself, which the rule called reads or writes,"));
                    }
                    lent.push((*mutable, place));
                }
            }
            for (i, a) in args.iter().enumerate() {
                let Some(Expr { kind: ExprKind::Borrow { mutable: true, place }, .. }) = a else { continue };
                let others = args.iter().enumerate().filter(|(j, _)| *j != i).filter_map(|(_, a)| a.as_ref());
                let meanwhile = others.filter_map(|other| changes(p, rules, other, place));
                out.extend(meanwhile.map(|at| alias(p, at, &format!("`{}`", p.snippet(place.span)))));
            }
        }
        ExprKind::Method { args, .. } => out.extend(args.iter().filter_map(|a| taken(p, None, Mode::Val, &a.value))),
        _ => {}
    }
    out
}

/// The call inside the argument `other` that changes `place` while it is lent beside it.
fn changes<'a>(p: &'a Program, rules: &[Effects], other: &'a Expr, place: &Place) -> Option<&'a Expr> {
    let mut found = None;
    walk_expr(p, other, &mut |x| {
        // What `other` itself lends is compared above.
        if found.is_some() || std::ptr::eq(x, other) && matches!(x.kind, ExprKind::Borrow { .. }) {
            return;
        }
        let does = match (&x.kind, &place.root) {
            (ExprKind::Borrow { mutable: true, place: inner }, _) => overlap(p, inner, place),
            (ExprKind::Call { callee: Callee::Rule(r), .. }, PlaceRoot::State(s)) => {
                rules.get(r.index()).is_some_and(|fx| fx.writes.contains(s))
            }
            _ => false,
        };
        if does {
            found = Some(x);
        }
    });
    found
}

fn alias(p: &Program, a: &Expr, other: &str) -> Diag {
    let what = format!("`{}` and {other} may be one place, and the call changes it", p.snippet(a.span));
    Diag::error("E-PLACE-ALIAS", a.span, what).with_note("copy one of them into a `let` first")
}

/// Whether `a` is what a parameter of this mode takes: a place where it is `mut` or `ref`, else a value.
fn taken(p: &Program, x: Option<&Param>, mode: Mode, a: &Expr) -> Option<Diag> {
    let (word, given) = match (&a.kind, mode) {
        (ExprKind::Borrow { mutable: true, .. }, Mode::Mut) | (ExprKind::Borrow { mutable: false, .. }, Mode::Ref) => {
            return None;
        }
        (ExprKind::Borrow { mutable, .. }, _) => (None, if *mutable { "mut " } else { "ref " }),
        (_, Mode::Mut) => (Some("mut "), ""),
        (_, Mode::Ref) => (Some("ref "), ""),
        (_, Mode::Val | Mode::Own) => return None,
    };
    let text = p.snippet(a.span);
    let bare = text.strip_prefix(given).unwrap_or(text).trim_start();
    let name = x.map_or("this", |x| &x.name);
    let d = match (word, mode) {
        (Some("mut "), _) => {
            Diag::error("E-TYPE-MISMATCH", a.span, format!("the call changes `{name}`, and this does not say so"))
        }
        (Some(_), _) => Diag::error("E-TYPE-MISMATCH", a.span, format!("`{name}` is lent, and this does not say so")),
        (None, _) => Diag::error("E-TYPE-MISMATCH", a.span, "a value is taken here, and no place is lent"),
    };
    let want = format!("{}{bare}", word.unwrap_or_default());
    Some(d.with_expected(want.clone(), text).with_edit(a.span, want))
}

/// Whether one place is inside the other, or may be: two keys are two places only where both are literals that differ.
fn overlap(p: &Program, a: &Place, b: &Place) -> bool {
    let one_root = match (&a.root, &b.root) {
        (PlaceRoot::State(s), PlaceRoot::State(t)) => s == t,
        (PlaceRoot::Local { name, .. }, PlaceRoot::Local { name: other, .. }) => name == other,
        (PlaceRoot::Device(d), PlaceRoot::Device(e)) => d == e,
        _ => false,
    };
    let literal = |e: &Expr| matches!(e.kind, ExprKind::Int(_) | ExprKind::Text(_) | ExprKind::Num(_));
    let apart = |steps: (&PlaceStep, &PlaceStep)| match steps {
        (PlaceStep::Field(f), PlaceStep::Field(g)) => f != g,
        (PlaceStep::Index(k), PlaceStep::Index(l)) => {
            literal(k) && literal(l) && p.snippet(k.span) != p.snippet(l.span)
        }
        _ => false,
    };
    one_root && !a.path.iter().zip(&b.path).any(apart)
}

/// Nobody outside of the program has a place to lend or a value to hold: a rule that wants one of them is called by
/// rules and tests alone. A trace hands on what an owner in its world holds.
fn from_outside(p: &Program, d: DeclRef) -> Vec<Diag> {
    let wants = |r: RuleId, trace: bool| {
        let r = p.rule(r);
        let place = r.params.iter().find(|x| matches!(x.mode, Mode::Mut | Mode::Ref));
        let owned = r.params.iter().find(|x| x.mode == Mode::Own).filter(|_| !trace);
        match (place, owned) {
            (Some(x), _) => Some(format!("no place to lend it as `{}`", x.name)),
            (None, Some(x)) => Some(format!("no owned value to hand it as `{}`", x.name)),
            (None, None) if !r.generics.is_empty() => Some(format!("no type for its `{}`", r.generics[0].name)),
            (None, None) => (r.result_own && !trace).then(|| "nothing that would own what it gives".to_string()),
        }
    };
    let wrong = |at, r: RuleId, who: &str, trace: bool| {
        let what = format!("{who} calls `{}`, and has {}", p.rule(r).info.name, wants(r, trace)?);
        Some(Diag::error("E-PLACE-ESCAPE", at, what))
    };
    match d {
        DeclRef::Rule(r) if !p.rule(r).triggers.is_empty() => {
            wrong(p.rule(r).info.name_span, r, "what `@on` names", false).into_iter().collect()
        }
        DeclRef::Rule(r) if let Some(key) = &p.rule(r).idempotent => {
            let what = "a call that comes again gets the reply that was kept: whoever";
            wrong(key.span, r, what, false).into_iter().collect()
        }
        DeclRef::Law(l) => {
            let traced = p.law(l).params.iter().filter_map(|x| match &x.ty {
                Ty::Trace(set) => Some((x.span, &set.rules)),
                _ => None,
            });
            traced.flat_map(|(at, rules)| rules.iter().filter_map(move |r| wrong(at, *r, "a trace", true))).collect()
        }
        DeclRef::App(a) => {
            let named = p.app(a).named();
            let rules = named.into_iter().filter_map(|d| if let DeclRef::Rule(r) = d { Some(r) } else { None });
            rules.filter_map(|r| wrong(p.app(a).info.name_span, r, "who uses the app", false)).collect()
        }
        _ => Vec::new(),
    }
}
