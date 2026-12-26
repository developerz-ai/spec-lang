//! What a test, or a law without a trace, is about: what it calls and holds against something. The rest of it says how much
//! it asks, and whether what came is right: the list of a `for`, the condition of an `if`, an argument, a constant.

use spec_lang_ir::visit::walk_stmts_in_block;
use spec_lang_ir::{
    BinOp, Block, Callee, DeclRef, Expect, Expr, ExprKind, LambdaBody, NameTarget, Program, RuleKind, Stmt, StmtKind,
    UnOp,
};
use spec_lang_syntax::Span;
use std::collections::{BTreeSet, HashMap};

/// What the program says of a declaration.
#[derive(Clone, Copy)]
pub(super) struct Known<'f> {
    /// Somebody calls it that is no check.
    pub(super) is_open: &'f dyn Fn(DeclRef) -> bool,
    /// Nobody can tell afterwards that it ran.
    pub(super) is_quiet: &'f dyn Fn(DeclRef) -> bool,
}

#[derive(Default)]
pub(super) struct About {
    pub(super) subjects: BTreeSet<DeclRef>,
    /// What says by itself whether something is right, `assert is_fine(x);`: no value stands there that it is held against.
    pub(super) judges: BTreeSet<DeclRef>,
    /// The lists of which it asks something of every item, `for x in inputs`, and that stand nowhere else in it: one item
    /// more changes nothing for the others.
    pub(super) rounds: BTreeSet<DeclRef>,
}

impl About {
    pub(super) fn of(p: &Program, d: DeclRef, known: Known<'_>) -> Self {
        let mut reader = Reader { p, known, lets: HashMap::new(), about: About::default() };
        match d {
            DeclRef::Law(l) => reader.asserted(&p.law(l).body, true),
            DeclRef::Test(t) => reader.steps(&p.test(t).body),
            _ => {}
        }
        let mut about = reader.about;
        let judges = std::mem::take(&mut about.judges);
        let (open, own): (BTreeSet<DeclRef>, BTreeSet<DeclRef>) = judges.into_iter().partition(|d| (known.is_open)(*d));
        about.subjects.extend(open);
        about.subjects.retain(|d| !own.contains(d));
        // Alone, it is what the check is there for.
        if about.subjects.is_empty() {
            about.subjects = own;
        } else {
            about.judges = own;
        }
        let all = p.info(d).span;
        about.rounds.retain(|list| p.names_in(all).filter(|n| n.to == NameTarget::Decl(*list)).count() == 1);
        about
    }
}

struct Reader<'p, 'f> {
    p: &'p Program,
    known: Known<'f>,
    /// The value of each `let`, by the place of its name.
    lets: HashMap<Span, &'p Expr>,
    about: About,
}

impl<'p> Reader<'p, '_> {
    fn steps(&mut self, body: &'p Block) {
        let mut all: Vec<&'p Stmt> = Vec::new();
        walk_stmts_in_block(self.p, body, &mut |s| all.push(s));
        for s in all {
            match &s.kind {
                StmtKind::Let { value, .. } => {
                    let name = self.p.names_in(s.span).find_map(|n| match n.to {
                        NameTarget::Local(at) if at == n.span => Some(at),
                        _ => None,
                    });
                    self.lets.extend(name.map(|at| (at, value)));
                }
                StmtKind::Assert(e) => self.asserted(e, true),
                StmtKind::For { iter, body, .. } => {
                    if body.stmts.iter().all(|s| leads_nowhere(self.p, s, self.known.is_quiet)) {
                        self.goes_over(iter);
                    }
                }
                // Nothing comes of such a call but that it fails.
                StmtKind::Expr(e) if self.asked(e).iter().all(|d| (self.known.is_quiet)(*d)) => self.asserted(e, true),
                StmtKind::Expect { subject: e, .. } | StmtKind::Expr(e) | StmtKind::Assign { value: e, .. } => {
                    self.about.subjects.extend(self.asked(e));
                }
                _ => {}
            }
        }
    }

    fn goes_over(&mut self, all: &Expr) {
        if let ExprKind::Const(c) = all.kind {
            self.about.rounds.insert(DeclRef::Const(c));
        }
    }

    /// What an assertion asks. `is_so`: it holds only where this is true, so that more to be true in it asks for more.
    fn asserted(&mut self, e: &'p Expr, is_so: bool) {
        match &e.kind {
            ExprKind::Binary(BinOp::And | BinOp::Or, a, b) => {
                self.asserted(a, is_so);
                self.asserted(b, is_so);
            }
            // The left of it says when the right is asked.
            ExprKind::Binary(BinOp::Implies, _, then) => self.asserted(then, is_so),
            ExprKind::Unary(UnOp::Not, x) => self.asserted(x, false),
            ExprKind::Compare(first, rest) => {
                let all: Vec<&'p Expr> = std::iter::once(first.as_ref()).chain(rest.iter().map(|(_, x)| x)).collect();
                if all.iter().any(|x| matches!(x.kind, ExprKind::Bool(_))) {
                    return all.into_iter().for_each(|x| self.asserted(x, false));
                }
                let sides: Vec<BTreeSet<DeclRef>> = all.into_iter().map(|x| self.asked(x)).collect();
                // Of `price(n) == wanted(n)` with one that is open, the other is what the check knows better by.
                let is_open = self.known.is_open;
                let has_open = |side: &BTreeSet<DeclRef>| side.iter().any(|d| is_open(*d));
                let is_held = sides.iter().any(has_open);
                self.about.subjects.extend(sides.into_iter().filter(|side| !is_held || has_open(side)).flatten());
            }
            ExprKind::Call { callee, args, .. } if called(callee).is_some() => {
                self.about.judges.extend(called(callee));
                for x in args.iter().flatten() {
                    let of = self.asked(x);
                    self.about.subjects.extend(of);
                }
            }
            ExprKind::Method { recv, name, args } => {
                let says =
                    args.iter().find_map(|a| if let ExprKind::Lambda(l) = a.value.kind { Some(l) } else { None });
                let (before, body) =
                    (self.about.subjects.len() + self.about.judges.len(), says.map(|l| &self.p.lambda(l).body));
                if let Some(LambdaBody::Expr(body)) = body {
                    if is_so && name == "all" && only_asks(self.p, body.span, self.known.is_quiet) {
                        self.goes_over(recv);
                    }
                    self.asserted(body, is_so && matches!(name.as_str(), "all" | "any"));
                }
                // Where that asks something of each, these say of how many.
                if self.about.subjects.len() + self.about.judges.len() == before {
                    let of = self.asked(recv);
                    self.about.subjects.extend(of);
                }
            }
            // Who gives it a name may use it twice, and the other way round.
            ExprKind::Local(_) => self.bound(e).into_iter().for_each(|value| self.asserted(value, false)),
            _ => {
                let of = self.asked(e);
                self.about.subjects.extend(of);
            }
        }
    }

    /// What is called to give this value. An argument is what that is asked with.
    fn asked(&self, e: &'p Expr) -> BTreeSet<DeclRef> {
        let of = |all: Vec<&'p Expr>| all.into_iter().flat_map(|x| self.asked(x)).collect();
        match &e.kind {
            ExprKind::Call { callee, args, .. } => match called(callee) {
                Some(d) => [d].into(),
                None => of(args.iter().flatten().collect()),
            },
            ExprKind::Local(_) => self.bound(e).map(|value| self.asked(value)).unwrap_or_default(),
            ExprKind::Prop { recv, .. } | ExprKind::Index { recv, .. } | ExprKind::Method { recv, .. } => {
                self.asked(recv)
            }
            ExprKind::Unary(_, x) | ExprKind::TryCall(x) | ExprKind::Is { value: x, .. } => self.asked(x),
            ExprKind::Else { value, .. } => self.asked(value),
            ExprKind::Binary(_, a, b) => of(vec![a, b]),
            ExprKind::If { then, els, .. } => of(vec![then, els]),
            ExprKind::Tuple(all) | ExprKind::List(all) | ExprKind::SetOf(all) => of(all.iter().collect()),
            ExprKind::Compare(first, rest) => {
                of(std::iter::once(first.as_ref()).chain(rest.iter().map(|(_, x)| x)).collect())
            }
            _ => BTreeSet::new(),
        }
    }

    fn bound(&self, e: &Expr) -> Option<&'p Expr> {
        self.p
            .names_in(e.span)
            .find_map(|n| if let NameTarget::Local(at) = n.to { self.lets.get(&at).copied() } else { None })
    }
}

/// Whether the world after a step of a test is the one before it, and the next step comes in any case.
pub(super) fn leads_nowhere(p: &Program, step: &Stmt, is_quiet: &dyn Fn(DeclRef) -> bool) -> bool {
    let asks = |e: &Expr| only_asks(p, e.span, is_quiet);
    let all = |body: &Block| body.stmts.iter().all(|s| leads_nowhere(p, s, is_quiet));
    match &step.kind {
        StmtKind::Let { value, .. } | StmtKind::Assert(value) => asks(value),
        StmtKind::Expect { subject, expect: Expect::Fail(_) } => match &subject.kind {
            // A rule that is refused has changed nothing.
            ExprKind::Call { callee: Callee::Rule(r), args, .. } => {
                p.rule(*r).kind == RuleKind::Rule && args.iter().flatten().all(asks)
            }
            _ => asks(subject),
        },
        StmtKind::Expect { subject, expect: Expect::Value(value) } => asks(subject) && asks(value),
        StmtKind::For { iter, body, .. } => asks(iter) && all(body),
        StmtKind::If { cond, then, els } => asks(cond) && all(then) && els.as_ref().is_none_or(all),
        _ => false,
    }
}

/// No rule that writes is named there.
fn only_asks(p: &Program, span: Span, is_quiet: &dyn Fn(DeclRef) -> bool) -> bool {
    p.names_in(span).all(|n| !matches!(n.to, NameTarget::Decl(d) if !is_quiet(d)))
}

fn called(callee: &Callee) -> Option<DeclRef> {
    match callee {
        Callee::Fn(f) => Some(DeclRef::Fn(*f)),
        Callee::Rule(r) => Some(DeclRef::Rule(*r)),
        _ => None,
    }
}
