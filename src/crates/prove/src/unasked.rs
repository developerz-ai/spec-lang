//! A promise that a caller owes, a `@pre` or the type of an argument, where nobody rules on the caller: the arm of a
//! handler, what the compiler makes for an `@access`, an event, a timer or a user. A run may be stopped there though
//! everything that has a report is proven. Every body of the LIR is asked, so one that the lowering learns to make tomorrow
//! is, too.

use crate::claim::End;
use crate::draw::Decl;
use crate::encode::NotSeen;
use crate::rests::Rest;
use crate::run::{Report, declarations, hidden_body, written};
use spec_lang_ir::{DeclRef, FnId, PretendId, Program, RuleId, RuleKind};
use spec_lang_lir::facts::{Callee, Facts};
use spec_lang_lir::node::{Expr, ExprKind};
use spec_lang_lir::{Fall, Info, Lir, Param, Pretend, walk};
use spec_lang_syntax::Span;
use std::collections::BTreeSet;

/// Who calls, and nobody rules on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum By {
    /// A declaration that the lowering made.
    Made(Decl),
    /// An arm of a handler: whoever performs an operation may come to it.
    Arm,
    /// An event, a timer or a user.
    Outside,
}

/// What is owed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Owes {
    Pre,
    /// A value of the type of this parameter.
    Arg(String),
}

/// A promise of a declaration in the text that such a one owes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Unasked {
    pub by: By,
    pub of: Decl,
    pub owes: Owes,
    /// Whoever calls, for a person.
    caller: String,
    pub piece: NotSeen,
    /// The report of the caller names the piece that it stands in: it is not listed again.
    pub is_listed: bool,
}

impl Owes {
    /// Whether a run that breaks it ends so.
    pub fn is(&self, end: &End) -> bool {
        match (self, end) {
            (Owes::Pre, End::Stop { code, .. }) => *code == "E-CLAIM-PRE",
            (Owes::Arg(name), End::Stop { code, says, .. }) => {
                *code == "E-CLAIM" && *says == format!("argument `{name}`: ")
            }
            (_, End::Fail(_) | End::Body) => false,
        }
    }
}

impl Unasked {
    /// Whether the two say the same.
    pub fn is_as(&self, other: &Unasked) -> bool {
        (&self.owes, &self.caller) == (&other.owes, &other.caller)
    }

    /// What a proof within `name` says of it that takes it as given.
    pub fn rest(&self, name: &str) -> Rest {
        let what = match &self.owes {
            Owes::Pre => "pre".to_string(),
            Owes::Arg(arg) => format!("arg:{arg}"),
        };
        let why = format!("nobody looks into {}, which calls it", self.caller);
        Rest { claim: format!("{name}#{what}"), level: "stated", why, call: None }
    }
}

/// All of them.
pub(crate) fn all(prog: &Program, lir: &Lir, facts: &Facts) -> Vec<Unasked> {
    let own: BTreeSet<Decl> = declarations(prog, lir).into_iter().collect();
    let asks = Asks { lir, facts, own: &own };
    let mut out = Vec::new();
    for d in made(lir, &own) {
        let name = format!("what runs for `{}`", made_for(lir, d.info(lir)));
        let mut look = |e: &Expr| out.extend(asks.owed((By::Made(d), &name, &[]), d.params(lir), e));
        match d {
            Decl::Fn(f) => walk::fn_exprs(lir.func(f), &mut look),
            Decl::Rule(r) => walk::rule_exprs(lir.rule(r), &mut look),
        }
    }
    for p in &lir.pretends {
        let ops = lir.handlers.get(p.handler.index()).map(|h| (&h.name, &h.ops));
        for (i, arm) in p.arms.iter().enumerate() {
            let (Some(arm), Some((handler, ops))) = (arm, ops) else { continue };
            let op = ops.get(i).map_or("", |o| o.name.as_str());
            let name = format!("the arm of `{}` for `{handler}.{op}`", p.name);
            walk::exprs(&arm.body, &mut |e| out.extend(asks.owed((By::Arm, &name, &[]), &[], e)));
        }
        let name = format!("what `{}` begins with", p.name);
        for e in p.config.iter().chain(&p.state).filter_map(|p| p.default.as_ref()) {
            walk::exprs(e, &mut |e| out.extend(asks.owed((By::Arm, &name, &[]), &[], e)));
        }
    }
    out.extend(asks.woken(prog));
    out
}

/// What a declaration owes in a piece of its own that nobody looked into: a `machine` body, a `task`, or a form without
/// terms. Its report names the piece, and has no claim there.
pub(crate) fn behind(prog: &Program, lir: &Lir, facts: &Facts, reports: &[Report]) -> Vec<Unasked> {
    let own: BTreeSet<Decl> = declarations(prog, lir).into_iter().collect();
    let asks = Asks { lir, facts, own: &own };
    let mut out = Vec::new();
    for r in reports.iter().filter(|r| !r.not_seen.is_empty()) {
        let is_hidden = hidden_body(r.decl.body(lir)).is_some()
            || matches!(r.decl, Decl::Rule(d) if lir.rule(d).kind == RuleKind::Task);
        let within = |at: Span, piece: Span| at.file == piece.file && piece.lo <= at.lo && at.hi <= piece.hi;
        let in_a_piece = |at: Span| r.not_seen.iter().filter_map(|n| n.span).any(|piece| within(at, piece));
        let name = format!("all of `{}`", r.name);
        let mut look = |e: &Expr| {
            if is_hidden || in_a_piece(e.span) {
                let owed = asks.owed((By::Made(r.decl), &name, &[]), r.decl.params(lir), e);
                let is_ruled = |u: &Unasked| r.claims.iter().any(|c| c.span == e.span && u.owes.is(&c.end));
                out.extend(owed.into_iter().filter(|u| !is_ruled(u)).map(|u| Unasked { is_listed: true, ..u }));
            }
        };
        match r.decl {
            Decl::Fn(f) => walk::fn_exprs(lir.func(f), &mut look),
            // What the lowering made of it stands at its place.
            Decl::Rule(_) => {
                lir.rules.iter().filter(|d| d.info.span == r.span).for_each(|d| walk::rule_exprs(d, &mut look));
            }
        }
    }
    out
}

/// The arms of each handler that the program writes: what tests run for it. No declaration owns them, and nobody rules on
/// what they promise themselves.
pub fn arms(prog: &Program, lir: &Lir) -> Vec<(DeclRef, NotSeen)> {
    let named = |(id, p): (PretendId, &Pretend)| {
        let handler = lir.handlers.get(p.handler.index()).map_or("", |h| &h.name);
        let what = format!("the arms of `{}`, which tests run for `{handler}`", p.name);
        (DeclRef::Pretend(id), NotSeen { span: Some(p.span), what })
    };
    let all = (0..).map(PretendId).zip(&lir.pretends).map(named);
    all.filter(|(d, _)| prog.module(prog.info(*d).module).library.is_none()).collect()
}

/// Every function and rule that stands for none of the text: not one of `own`, a copy of one, the part of a rule behind
/// its `@idempotent`, or the call of one for somebody (`Rule.on_behalf`), which are ruled on with it. Of a `task` the body is
/// named as a whole.
fn made(lir: &Lir, own: &BTreeSet<Decl>) -> Vec<Decl> {
    let fns = (0..).map(FnId).take(lir.fns.len()).map(Decl::Fn);
    let rules = (0..).map(RuleId).take(lir.rules.len());
    let tasks: Vec<Span> = lir.rules.iter().filter(|r| r.kind == RuleKind::Task).map(|r| r.info.span).collect();
    let stands_alone = |r: &RuleId| {
        let r = lir.rule(*r);
        r.first_of.is_none() && r.on_behalf.is_none()
    };
    let all = fns.chain(rules.filter(stands_alone).map(Decl::Rule));
    all.filter(|d| !own.contains(&d.origin(lir)) && !tasks.contains(&d.info(lir).span)).collect()
}

/// The declaration of the text that something is made for, by its place.
fn made_for<'l>(lir: &'l Lir, made: &'l Info) -> &'l str {
    let states = lir.states.iter().map(|s| &s.info);
    let rules = lir.rules.iter().map(|r| &r.info);
    let types = lir.types.iter().map(|t| &t.info);
    let flows = lir.flows.iter().map(|f| &f.info);
    let mut all = states.chain(flows).chain(types).chain(rules).filter(|i| i.span == made.span);
    all.next().map_or(&made.qualified, |i| &i.qualified)
}

struct Asks<'a> {
    lir: &'a Lir,
    facts: &'a Facts,
    own: &'a BTreeSet<Decl>,
}

/// Who calls, what it is called for a person, and the calls whose defaults it stands in.
type From<'a> = (By, &'a str, &'a [Decl]);

impl Asks<'_> {
    /// What the call `e` owes. An argument that is a parameter of the caller with the same type was asked for there.
    fn owed(&self, from: From<'_>, params: &[Param], e: &Expr) -> Vec<Unasked> {
        let (called, args) = match &e.kind {
            ExprKind::CallFn { func, args } => (Decl::Fn(*func), args),
            ExprKind::CallRule { rule, args, .. } => (Decl::Rule(*rule), args),
            _ => return Vec::new(),
        };
        let is_kept = |p: &Param, arg: &Option<Expr>| {
            let same = |name: &String| params.iter().any(|own| own.name == *name && own.check == p.check);
            matches!(arg.as_ref().map(|a| &a.kind), Some(ExprKind::Local(name)) if same(name))
        };
        let given = called.params(self.lir).iter().zip(args).map(|(p, arg)| (p, arg.is_some(), is_kept(p, arg)));
        self.pieces(from, called, given)
    }

    /// `given`: of each parameter whether there is a value for it, and whether that is known to be of its type.
    fn pieces<'p>(
        &self,
        (by, name, behind): From<'_>,
        called: Decl,
        given: impl Iterator<Item = (&'p Param, bool, bool)>,
    ) -> Vec<Unasked> {
        // One that is made for somebody has them before the parameters of the rule.
        let on_behalf = if let Decl::Rule(r) = called { self.lir.rule(r).on_behalf } else { None };
        let of = on_behalf.map_or(called.origin(self.lir), Decl::Rule);
        if !self.own.contains(&of) {
            return Vec::new();
        }
        let given: Vec<_> = given.skip(usize::from(on_behalf.is_some())).collect();
        let span = Some(of.info(self.lir).span);
        let pre = (!of.pre(self.lir).is_empty()).then_some(Owes::Pre);
        let open = given.iter().filter(|(p, _, is_kept)| !is_kept && self.asks(p));
        let args = open.map(|(p, ..)| Owes::Arg(p.name.clone()));
        let piece = |owes| {
            let promise = match &owes {
                Owes::Pre => "its `@pre`".to_string(),
                Owes::Arg(arg) => format!("the type of its `{arg}`"),
            };
            let what = format!("{promise}, where {name} calls it");
            Unasked { by, of, owes, caller: name.to_string(), piece: NotSeen { span, what }, is_listed: false }
        };
        let mut out: Vec<Unasked> = pre.into_iter().chain(args).map(piece).collect();
        // The default is worked out by whoever leaves the argument out.
        let left_out = given.iter().filter(|(_, has_one, _)| !has_one).filter_map(|(p, ..)| p.default.as_ref());
        if !behind.contains(&called) {
            let behind = [behind, &[called]].concat();
            left_out.for_each(|e| walk::exprs(e, &mut |e| out.extend(self.owed((by, name, &behind), &[], e))));
        }
        out
    }

    fn asks(&self, p: &Param) -> bool {
        !p.trusted && !self.facts.check_is_trivial(&p.check)
    }

    /// What is asked of the calls that nobody in the text makes. An event hands on what it was emitted with, and a timer
    /// nothing. A user gives values of the types.
    fn woken(&self, prog: &Program) -> Vec<Unasked> {
        let mut out = Vec::new();
        for e in &self.lir.events {
            let name = format!("the event `{}`", e.info.qualified);
            for l in &e.listeners {
                let given = self.lir.rule(l.rule).params.iter().zip(&l.args).map(|(p, arg)| {
                    let from = arg.map(|i| e.params.get(i as usize));
                    (p, from.is_some(), from.flatten().is_some_and(|given| given.check == p.check))
                });
                out.extend(self.pieces((By::Outside, &name, &[]), Decl::Rule(l.rule), given));
            }
        }
        let nothing = |r: RuleId| self.lir.rule(r).params.iter().map(|p| (p, false, false));
        if let Some(k) = &self.lir.kernel {
            let timed = |f: &Fall| if let Fall::Timer(i) = f { k.timers.get(*i as usize) } else { None };
            for t in k.falls.iter().filter_map(timed) {
                out.extend(self.pieces((By::Outside, "a timer", &[]), Decl::Rule(t.rule), nothing(t.rule)));
            }
        }
        for d in self.own {
            let Some(door) = written(prog, self.lir, *d).and_then(|d| prog.door(d)) else { continue };
            let given = d.params(self.lir).iter().map(|p| (p, true, true));
            out.extend(self.pieces((By::Outside, &format!("a user by {door}"), &[]), *d, given));
        }
        out
    }
}

/// Whether a call of `rule` can come to where `by` owes something.
pub(crate) fn comes_to(facts: &Facts, rule: RuleId, by: By) -> bool {
    let does = facts.callee(Callee::Rule(rule));
    match by {
        By::Made(Decl::Fn(f)) => does.calls.contains(&Callee::Fn(f)),
        By::Made(Decl::Rule(r)) => does.calls.contains(&Callee::Rule(r)),
        By::Arm => !does.ops.is_empty(),
        // It is no part of any call in the text: one that emits ends before the event is handed on.
        By::Outside => false,
    }
}
