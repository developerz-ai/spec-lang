//! What a wrong answer to a question costs, which says what is asked first.

use crate::diff::{Answer, Place};
use crate::gave::Gave;
use spec_lang_engine::Value;
use spec_lang_ident::Index;
use spec_lang_ir::visit::{exprs_of, types_of, walk_expr};
use spec_lang_ir::*;
use spec_lang_mutate::{Mutant, Op};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Cost {
    /// Somebody may do more, or less, than they should.
    Who,
    Money,
    /// Another thing is kept.
    Stored,
    /// Another thing is sent.
    Leaves,
    Other,
    /// It is refused either way, and only the reason is another.
    Reason,
}

impl Cost {
    pub fn as_str(self) -> &'static str {
        match self {
            Cost::Who => "who may",
            Cost::Money => "money",
            Cost::Stored => "what is kept",
            Cost::Leaves => "what is sent",
            Cost::Other => "what it answers",
            Cost::Reason => "which reason it gives",
        }
    }
}

/// The parameter that says who calls.
const CALLER: &str = "by";

/// Who asks what a change costs, of one program.
pub(super) struct Costs<'p> {
    p: &'p Program,
    /// The `fn`s that say who may.
    who: BTreeSet<FnId>,
}

impl<'p> Costs<'p> {
    pub(super) fn of(p: &'p Program) -> Costs<'p> {
        let mut todo: Vec<FnId> = p.flows.iter().flat_map(|f| &f.edges).filter_map(|e| Some(e.by?.f)).collect();
        for r in &p.rules {
            let guards = r.guards.iter().filter(|g| names_caller(p, &g.cond));
            guards.chain(&r.access).for_each(|g| called(p, &g.cond, &mut todo));
        }
        let mut who = BTreeSet::new();
        while let Some(f) = todo.pop() {
            if who.insert(f) {
                exprs_of(p, DeclRef::Fn(f)).into_iter().for_each(|e| called(p, e, &mut todo));
            }
        }
        Costs { p, who }
    }

    /// The most it can cost that one of `asked` answers otherwise, but for who may: by what they lean on.
    pub(super) fn most(&self, index: &Index, asked: &[DeclRef]) -> Cost {
        let reached: Vec<DeclRef> = index.reached(asked).into_iter().map(|e| e.r).collect();
        if reached.iter().any(|d| types_of(self.p, *d).into_iter().any(is_money)) {
            Cost::Money
        } else if reached.iter().any(|d| matches!(d, DeclRef::State(_))) {
            Cost::Stored
        } else if reached.iter().any(|d| matches!(d, DeclRef::Handler(_))) {
            Cost::Leaves
        } else {
            Cost::Other
        }
    }

    /// The most that `m` can cost, in a declaration where that is `most`.
    pub(super) fn at_most(&self, m: &Mutant, most: Cost) -> Cost {
        if m.op == Op::GuardOrder {
            // Whoever is refused by both guards is refused whichever comes first.
            Cost::Reason
        } else if self.says_who(m) {
            Cost::Who
        } else {
            most
        }
    }

    /// What it costs that the program and the changed one do `both`.
    pub(super) fn cost(&self, m: &Mutant, both: &[Answer; 2]) -> Cost {
        let left = || both.iter().flat_map(|x| &x.left);
        let values = both.iter().flat_map(|x| if let Gave::Ok(v) = &x.gave { Some(v) } else { None });
        let there = left().flat_map(|x| x.value.iter().chain(&x.key));
        let is_kept = left().any(|x| matches!(x.place, Place::State(_)));
        let is_sent = left().any(|x| matches!(x.place, Place::Shown(_)));
        if both.iter().all(|x| matches!(x.gave, Gave::Refused(_))) {
            Cost::Reason
        } else if self.says_who(m) {
            Cost::Who
        } else if values.chain(there).chain(both[0].call.args.iter().flatten()).any(has_money) {
            Cost::Money
        } else if is_kept {
            Cost::Stored
        } else if is_sent {
            Cost::Leaves
        } else {
            Cost::Other
        }
    }

    /// Whether it changes something that says who may call.
    fn says_who(&self, m: &Mutant) -> bool {
        let is_in = |g: &&Guard| g.span.file == m.span.file && g.span.lo < m.span.hi && m.span.lo < g.span.hi;
        match m.decl {
            DeclRef::Fn(f) => self.who.contains(&f),
            DeclRef::Rule(r) => {
                let r = self.p.rule(r);
                r.access.iter().any(|g| is_in(&g))
                    || r.guards.iter().filter(is_in).any(|g| names_caller(self.p, &g.cond))
            }
            DeclRef::Flow(_) => true,
            _ => false,
        }
    }
}

fn names_caller(p: &Program, e: &Expr) -> bool {
    let mut names = false;
    walk_expr(p, e, &mut |x| names |= matches!(&x.kind, ExprKind::Local(name) if name == CALLER));
    names
}

fn called(p: &Program, e: &Expr, out: &mut Vec<FnId>) {
    walk_expr(p, e, &mut |x| {
        if let ExprKind::Call { callee: Callee::Fn(f), .. } = &x.kind {
            out.push(*f);
        }
    });
}

fn is_money(t: &Ty) -> bool {
    matches!(t, Ty::Qty(_, unit) if unit.currency().is_some()) || t.inside().into_iter().any(is_money)
}

fn has_money(v: &Value) -> bool {
    match v {
        Value::Qty(_, dim) => dim.currency().is_some(),
        Value::List(xs) | Value::Array(xs) => xs.iter().any(has_money),
        Value::Tuple(xs) | Value::Record(_, xs) | Value::Variant(_, _, xs) => xs.iter().any(has_money),
        Value::Set(xs) => xs.iter().any(has_money),
        Value::Map(m) => m.iter().any(|(k, v)| has_money(k) || has_money(v)),
        _ => false,
    }
}
