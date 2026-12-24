//! Which ways through a program no check went. It says where nobody looked, never that a place somebody saw is right.

use crate::plan::Check;
use crate::report::{Kind, Report};
use crate::runner::Runner;
use spec_lang_engine::watch::{Came, Edge, Ways, place};
use spec_lang_ir::visit::{walk_expr, walk_stmts_in_expr};
use spec_lang_ir::*;
use spec_lang_syntax::Span;
use spec_lang_types::Checked;
use spec_lang_world::stack::with_stack;
use spec_lang_world::{Config, Stopwatch};

/// What nobody exercised.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Coverage {
    pub uncovered: Vec<Uncovered>,
    /// The refusals that only generated runs came to, as `module.rule.Error`: no example says that one is right.
    pub derived_only: Vec<String>,
    /// Every place that was looked at, for whoever shows the text: those with nothing missing too.
    pub looked_at: Vec<LookedAt>,
}

/// A body or a choice, and the ways through it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LookedAt {
    pub what: What,
    pub at: Span,
    pub went: Vec<&'static str>,
    pub missing: Vec<&'static str>,
}

/// One way that no run went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Uncovered {
    pub decl: DeclRef,
    pub what: What,
    /// The choice as it is written.
    pub at: Span,
    pub missing: &'static str,
    /// Of an edge: how near a run came to it on the missing side.
    pub nearest: Option<u128>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    /// A `fn` or rule that no run called to its body.
    Body,
    Guard,
    /// Where a comparison of two `Int`s in a guard turns.
    Edge,
    If,
    While,
    Arm,
}

impl What {
    pub fn as_str(self) -> &'static str {
        match self {
            What::Body => "body",
            What::Guard => "guard",
            What::Edge => "edge",
            What::If => "if",
            What::While => "while",
            What::Arm => "arm",
        }
    }
}

/// Run `checks`, and say what none of them came to of the program's own `fn`s and rules, and of the laws among them.
pub fn covered(program: &Checked, checks: &[Check], config: Config) -> (Report, Coverage) {
    with_stack(|| {
        let clock = Stopwatch::start();
        let mut runner = Runner::watching(program, config);
        let (mut examples, mut drawn) = (Came::default(), Came::default());
        let mut results = Vec::new();
        for check in checks {
            let judged = runner.check(*check);
            let of = if matches!(judged.check.kind, Kind::Case | Kind::Test) { &mut examples } else { &mut drawn };
            of.add(judged.came);
            results.push(judged.check);
        }
        let p = &program.prog;
        let refused = |came: &Came, g: &Guard| came.choices.get(&place(g.cond.span)).is_some_and(|w| w.no);
        let guards = p.own().filter_map(|d| if let DeclRef::Rule(r) = d { Some(p.rule(r)) } else { None });
        let derived_only = guards
            .flat_map(|r| r.clauses().map(move |(_, g)| (r, g)))
            .filter(|(_, g)| refused(&drawn, g) && !refused(&examples, g))
            .map(|(r, g)| format!("{}.{}", p.qualified(&r.info), g.error.error.name))
            .collect();
        examples.add(drawn);
        let (mut uncovered, mut looked_at) = (Vec::new(), Vec::new());
        for decl in p.own() {
            let look = Look { p, came: &examples, decl, found: Vec::new(), looked_at: Vec::new() }.of();
            uncovered.extend(look.found);
            looked_at.extend(look.looked_at);
        }
        let report = Report { config, checks: results, micros: clock.elapsed().as_micros() };
        (report, Coverage { uncovered, derived_only, looked_at })
    })
}

/// What of `of` runs never came to, when `came` is all that they came to.
pub fn uncovered(p: &Program, came: &Came, of: impl IntoIterator<Item = DeclRef>) -> Vec<Uncovered> {
    let look = |decl| Look { p, came, decl, found: Vec::new(), looked_at: Vec::new() }.of().found;
    of.into_iter().flat_map(look).collect()
}

/// The operands of `and` and `or` in the bodies and guards of `of` that never decided anything, when `came` is all that
/// runs came to: one of an `or` that was never true, or one of an `and` that was never false. The branch may have gone
/// both ways for the other.
pub fn undecided(p: &Program, came: &Came, of: impl IntoIterator<Item = DeclRef>) -> Vec<Uncovered> {
    let mut out = Vec::new();
    for decl in of {
        let (body, guards) = match decl {
            DeclRef::Fn(f) => (p.func(f).body.expr(), Vec::new()),
            DeclRef::Rule(r) => (p.rule(r).body.expr(), p.rule(r).clauses().map(|(_, g)| &g.cond).collect()),
            _ => continue,
        };
        for whole in body.into_iter().chain(guards) {
            walk_expr(p, whole, &mut |e| {
                let ExprKind::Binary(op @ (BinOp::And | BinOp::Or), a, b) = &e.kind else { return };
                for part in [a, b] {
                    let ways = came.parts.get(&place(part.span)).copied().unwrap_or_default();
                    let (went, missing) = if *op == BinOp::Or { (ways.yes, "true") } else { (ways.no, "false") };
                    // One that nobody asked is behind a choice that is said already.
                    if !went && ways != Ways::default() {
                        out.push(Uncovered { decl, what: What::If, at: part.span, missing, nearest: None });
                    }
                }
            });
        }
    }
    out
}

/// A look at one declaration.
struct Look<'a> {
    p: &'a Program,
    came: &'a Came,
    decl: DeclRef,
    found: Vec<Uncovered>,
    looked_at: Vec<LookedAt>,
}

impl<'a> Look<'a> {
    fn of(mut self) -> Self {
        let p = self.p;
        let (body, guards) = match self.decl {
            DeclRef::Fn(f) => (&p.func(f).body, Vec::new()),
            // `@access(true)` lets everybody in, and says so.
            DeclRef::Rule(r) => {
                let asks = |g: &&Guard| !matches!(g.cond.kind, ExprKind::Bool(true));
                (&p.rule(r).body, p.rule(r).clauses().map(|(_, g)| g).filter(asks).collect())
            }
            DeclRef::Law(l) => {
                self.body(&p.law(l).body);
                return self;
            }
            _ => return self,
        };
        let name = p.info(self.decl).name_span;
        guards.iter().for_each(|g| self.guard(g));
        let Some(body) = body.expr() else { return self };
        self.look(What::Body, name, &[(self.ways(name).yes, "run")]);
        if self.ways(name).yes {
            self.body(body);
        } else if guards.iter().all(|g| self.ways(g.cond.span).yes) {
            // Else a guard that never let anybody through says why.
            self.miss(What::Body, name, "run", None);
        }
        self
    }

    fn look(&mut self, what: What, at: Span, ways: &[(bool, &'static str)]) {
        let that = |came: bool| ways.iter().filter(|w| w.0 == came).map(|w| w.1).collect();
        self.looked_at.push(LookedAt { what, at, went: that(true), missing: that(false) });
    }

    fn ways(&self, at: Span) -> Ways {
        self.came.choices.get(&place(at)).copied().unwrap_or_default()
    }

    fn miss(&mut self, what: What, at: Span, missing: &'static str, nearest: Option<u128>) {
        self.found.push(Uncovered { decl: self.decl, what, at, missing, nearest });
    }

    fn guard(&mut self, g: &'a Guard) {
        let ways = self.ways(g.cond.span);
        let both = [(ways.yes, "accepted"), (ways.no, "refused")];
        self.look(What::Guard, g.cond.span, &both);
        if ways == Ways::default() {
            return;
        }
        for (went, missing) in both {
            if !went {
                self.miss(What::Guard, g.cond.span, missing, None);
            }
        }
        let mut found = Vec::new();
        walk_expr(self.p, &g.cond, &mut |e| {
            if let ExprKind::Compare(_, rest) = &e.kind {
                found.extend(rest.iter().map(|(op, right)| (*op, e.span, right.span)));
            }
        });
        for (op, whole, right) in found {
            // On the side that holds the last value is on the edge itself, or one beside it.
            let (holds, fails) = match op {
                CmpOp::Le | CmpOp::Ge => (0, 1),
                CmpOp::Lt | CmpOp::Gt => (1, 0),
                CmpOp::Eq | CmpOp::Ne | CmpOp::In => continue,
            };
            let Some(Edge { holds: held, fails: failed }) = self.came.edges.get(&place(right)).copied() else {
                continue;
            };
            // A side nobody was on is the guard's to say.
            for (came, last, missing) in [(held, holds, "last that holds"), (failed, fails, "first that does not")] {
                if came.is_some_and(|n| n > last) {
                    self.miss(What::Edge, whole, missing, came.map(|n| n - last));
                }
            }
        }
    }

    fn body(&mut self, body: &'a Expr) {
        let mut choices = Vec::new();
        // A `match` without an arm that was taken is one nobody stood at.
        let taken = |arms: &mut dyn Iterator<Item = Span>| {
            let arms: Vec<Span> = arms.collect();
            let stood = arms.iter().any(|at| self.ways(*at).yes);
            arms.into_iter().filter(move |_| stood).map(|at| (What::Arm, at))
        };
        walk_expr(self.p, body, &mut |e| match &e.kind {
            ExprKind::If { cond, .. } => choices.push((What::If, cond.span)),
            ExprKind::Match { arms, .. } => choices.extend(taken(&mut arms.iter().map(|a| a.span))),
            _ => {}
        });
        walk_stmts_in_expr(self.p, body, &mut |s| match &s.kind {
            StmtKind::If { cond, .. } => choices.push((What::If, cond.span)),
            StmtKind::While { cond, .. } => choices.push((What::While, cond.span)),
            StmtKind::Match { arms, .. } => choices.extend(taken(&mut arms.iter().map(|a| a.span))),
            _ => {}
        });
        choices.sort_by_key(|(_, at)| (at.lo, at.hi));
        for (what, at) in choices {
            let ways = self.ways(at);
            match what {
                What::Arm => self.look(what, at, &[(ways.yes, "taken")]),
                _ => self.look(what, at, &[(ways.yes, "true"), (ways.no, "false")]),
            }
            match what {
                What::Arm if !ways.yes => self.miss(what, at, "taken", None),
                What::Arm => {}
                // A choice nobody stood at is behind one that is said already.
                _ if ways == Ways::default() => {}
                _ if !ways.yes => self.miss(what, at, "true", None),
                _ if !ways.no => self.miss(what, at, "false", None),
                _ => {}
            }
        }
    }
}
