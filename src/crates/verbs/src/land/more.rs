//! Whether a check that reads otherwise asks for all that it asked for.

use super::about;
use super::helpers::declared;
use super::weaker::{Finder, in_a_row, on_a_line};
use crate::diff::Which;
use spec_lang_diag::Diag;
use spec_lang_ir::refs::refs_of;
use spec_lang_ir::visit::walk_expr;
use spec_lang_ir::{
    BinOp, Block, CmpOp, DeclRef, Expect, Expr, ExprKind, LawDecl, NameTarget, Param, Program, Stmt, StmtKind, TestDecl,
};
use spec_lang_mutate::literals;
use spec_lang_syntax::Span;
use std::cell::Cell;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Asked {
    /// Each step of the test is there still; the law says the same of the traces of all its rules, and of more.
    More,
    /// The same steps, and another value is expected of one: as much is asked, and the program answers otherwise.
    Other,
    /// Or nobody can tell.
    Less,
}

/// What a warning says of a value that only an example names.
const SPECIAL: &str = "special here and named nowhere but in an example";

/// The value that a warning says is special.
pub(super) fn special(w: &Diag) -> Option<String> {
    let value = w.message.strip_suffix(SPECIAL)?.strip_suffix(" is ")?;
    (w.code == "E-SPECIAL").then(|| value.to_string())
}

impl Finder<'_> {
    pub(super) fn asks(&self, [a, b]: [DeclRef; 2]) -> Asked {
        let [p, q] = [self.pairs.program(Which::Old), self.pairs.program(Which::New)];
        let (gone, new) = self.apart([a, b], &|note| note != "why");
        if !(gone.is_empty() && new.is_empty()) {
            return Asked::Less;
        }
        match (a, b) {
            (DeclRef::Test(x), DeclRef::Test(y)) if self.draws(p.test(x), q.test(y)) => {
                let steps = Steps { finder: self, is_other: Cell::new(false) };
                // Where another check starts from its end, it is not over there.
                let is_last = !(self.is_start(Which::Old, a) || self.is_start(Which::New, b));
                let [old, new] = [&p.test(x).body, &q.test(y).body].map(|body| body.stmts.iter().collect::<Vec<_>>());
                match (steps.are_in(&old, &new, is_last), steps.is_other.get()) {
                    (true, false) => Asked::More,
                    (true, true) => Asked::Other,
                    (false, _) => Asked::Less,
                }
            }
            (DeclRef::Law(x), DeclRef::Law(y)) => {
                let (x, y) = (p.law(x), q.law(y));
                let sets = |which: Which, law: &LawDecl| -> Vec<_> {
                    law.traces().map(|(_, set)| self.names_of(which, set)).collect()
                };
                let (all, more) = (sets(Which::Old, x), sets(Which::New, y));
                // Each trace it spoke of is still one.
                let has_all = all.len() == more.len() && all.iter().zip(&more).all(|(was, now)| was.is_subset(now));
                let (rest, now) = (but_the_rules(x), but_the_rules(y));
                let is_same = rest.len() == now.len() && rest.iter().zip(&now).all(|(a, b)| self.says_the_same(*a, *b));
                if has_all && is_same { Asked::More } else { Asked::Less }
            }
            _ => Asked::Less,
        }
    }

    /// Whether a test draws what one drew, and maybe more beside it, and gives the same.
    fn draws(&self, x: &TestDecl, y: &TestDecl) -> bool {
        let head = |t: &TestDecl| Span { lo: t.info.name_span.lo, hi: t.body.span.lo, ..t.info.span };
        let is_there = |was: &Param| y.params.iter().any(|now| self.is_same(was.span, now.span));
        self.is_same(head(x), head(y))
            || x.result.is_none() && y.result.is_none() && x.cases.is_empty() && x.params.iter().all(is_there)
    }

    /// Whether a check of the program starts from the world that this test ends in.
    fn is_start(&self, which: Which, test: DeclRef) -> bool {
        self.pairs.index(which).leaning_on(test).into_iter().any(|d| d != test)
    }

    /// What a body that goes by values of examples alone says, and which of its values are new: those are what to look at.
    pub(super) fn specials(&self, refs: Option<[DeclRef; 2]>, specials: &[String]) -> Vec<String> {
        let new = refs.map(|[was, now]| {
            let [p, q] = [self.pairs.program(Which::Old), self.pairs.program(Which::New)];
            let was = literals(p.snippet(p.info(was).span));
            let now = literals(q.snippet(q.info(now).span));
            now.difference(&was).map(|value| format!("`{value}`")).collect::<Vec<_>>()
        });
        let new = new.filter(|new| !new.is_empty());
        let new = new.map(|new| format!("it names {}, which it did not", in_a_row(&new)));
        let are = if specials.len() == 1 { "is" } else { "are" };
        let special = format!("E-SPECIAL: {} {are} {SPECIAL}", in_a_row(specials));
        new.into_iter().chain([special]).collect()
    }

    /// Whether a law of a kind says what it said: the template does, and so does what it takes from the use, where something
    /// else stands that it does not speak of, a field more.
    pub(super) fn is_of_one_template(&self, [a, b]: [DeclRef; 2]) -> bool {
        let read = |which: Which, d: DeclRef| {
            let (p, DeclRef::Law(l)) = (self.pairs.program(which), d) else { return None };
            let (law, info) = (p.law(l), p.info(d));
            let word = info.origin.as_ref().map(|from| &from.word).filter(|word| !word.is_empty())?;
            let is_of_use = |at: Span| at.file == info.span.file && info.span.lo <= at.lo && at.hi <= info.span.hi;
            let mut taken = Vec::new();
            walk_expr(p, &law.body, &mut |e| taken.extend(is_of_use(e.span).then(|| on_a_line(p.snippet(e.span)))));
            let traces: Vec<_> = law.traces().map(|(_, set)| self.names_of(which, set)).collect();
            let named = refs_of(p, d).into_iter().filter_map(|r| declared(&r));
            // As the new program knows them.
            let named: Option<BTreeSet<DeclRef>> =
                named.map(|to| if which == Which::New { Some(to) } else { self.pairs.there(which, to) }).collect();
            Some((word, on_a_line(p.snippet(law.body.span)), taken, traces, named?))
        };
        read(Which::Old, a).is_some_and(|was| read(Which::New, b).is_some_and(|now| was == now))
    }

    /// Whether a text of the old program says and means what one of the new does.
    pub(super) fn is_same(&self, a: Span, b: Span) -> bool {
        let [p, q] = [self.pairs.program(Which::Old), self.pairs.program(Which::New)];
        on_a_line(&with_values(p, a)) == on_a_line(&with_values(q, b)) && self.elsewhere(a, b).is_none()
    }

    /// Whether a text of the old program says what one of the new does, where both may write a whole number each its way.
    pub(super) fn says_the_same(&self, a: Span, b: Span) -> bool {
        let one = |which: Which, at: Span| {
            let edits = &self.whole[usize::from(which == Which::New)];
            let inside = edits.iter().filter(|(x, _)| x.file == at.file && at.lo <= x.lo && x.hi <= at.hi);
            on_a_line(&with_edits(self.pairs.program(which), at, inside))
        };
        self.is_same(a, b) || one(Which::Old, a) == one(Which::New, b) && self.elsewhere(a, b).is_none()
    }

    /// Whether what stands there is a value, and nothing that has to be asked for one.
    pub(super) fn is_closed(&self, which: Which, span: Span) -> bool {
        let p = self.pairs.program(which);
        p.names_in(span).all(|n| match n.to {
            NameTarget::Variant(..) => true,
            NameTarget::Decl(d) => matches!(d, DeclRef::Type(_)) || plain(p, d).is_some(),
            _ => false,
        })
    }

    /// The first name in two texts that read the same which leads to one declaration in the old program, and in the new to
    /// another or to a local; or the other way round.
    pub(super) fn elsewhere(&self, a: Span, b: Span) -> Option<[String; 2]> {
        // Of each name its text, and the declaration where it is no local.
        let of = |which: Which, span: Span| -> Vec<(&str, Option<DeclRef>)> {
            let p = self.pairs.program(which);
            let named = p.names_in(span).filter_map(|n| match n.to {
                NameTarget::Decl(d) => plain(p, d).is_none().then_some((n.span, Some(d))),
                NameTarget::Local(_) => Some((n.span, None)),
                _ => None,
            });
            named.map(|(at, to)| (p.snippet(at), to)).collect()
        };
        let called = |which: Which, (text, to): (&str, Option<DeclRef>)| {
            let p = self.pairs.program(which);
            to.map_or_else(|| text.to_string(), |d| p.qualified(p.info(d)))
        };
        let is_one = |x: Option<DeclRef>, y: Option<DeclRef>| match (x, y) {
            (Some(was), Some(now)) => match self.pairs.there(Which::Old, was) {
                Some(there) => there == now,
                None => called(Which::Old, ("", x)) == called(Which::New, ("", y)),
            },
            (was, now) => was == now,
        };
        let (old, new) = (of(Which::Old, a), of(Which::New, b));
        let apart = old.into_iter().zip(new).find(|((_, x), (_, y))| !is_one(*x, *y));
        apart.map(|(x, y)| [called(Which::Old, x), called(Which::New, y)])
    }

    /// Whether a constant list has every item it had, and more.
    pub(super) fn has_grown(&self, [a, b]: [DeclRef; 2]) -> bool {
        let (DeclRef::Const(x), DeclRef::Const(y)) = (a, b) else { return false };
        let [p, q] = [self.pairs.program(Which::Old), self.pairs.program(Which::New)];
        match (&p.constant(x).value.kind, &q.constant(y).value.kind) {
            (ExprKind::List(old), ExprKind::List(new)) => has_all(old, new, &|a, b| self.is_same(a.span, b.span)),
            _ => false,
        }
    }

    /// Whether other tests of the new program ask all that a test of the old one asked: each of its steps stands in one of
    /// them, behind the steps that led to it.
    pub(super) fn is_in_others(&self, test: DeclRef) -> bool {
        let [p, q] = [self.pairs.program(Which::Old), self.pairs.program(Which::New)];
        let DeclRef::Test(x) = test else { return false };
        let old = p.test(x);
        // What one draws or starts from is its own, and where it ends is what another starts from.
        if self.is_start(Which::Old, test) || !(old.params.is_empty() && old.given.is_empty() && old.cases.is_empty()) {
            return false;
        }
        let itself = self.pairs.there(Which::Old, test);
        let others: Vec<Vec<&Stmt>> = q
            .own()
            .filter_map(|d| if let DeclRef::Test(t) = d { Some((d, q.test(t))) } else { None })
            // One that starts from another world now asks nothing of the one that this began in, itself too.
            .filter(|(_, t)| t.given.is_empty())
            .filter(|(d, t)| itself == Some(*d) || t.params.is_empty() && t.cases.is_empty())
            .map(|(_, t)| t.body.stmts.iter().collect())
            .collect();
        (0..old.body.stmts.len()).all(|i| {
            let leads = |s: &&Stmt| !matches!(s.kind, StmtKind::Assert(_));
            let wanted: Vec<&Stmt> = old.body.stmts[..i].iter().filter(leads).chain(old.body.stmts.get(i)).collect();
            others.iter().any(|new| {
                let steps = Steps { finder: self, is_other: Cell::new(false) };
                steps.are_in(&wanted, new, true) && !steps.is_other.get()
            })
        })
    }
}

/// A law without the types of its traces.
fn but_the_rules(law: &LawDecl) -> Vec<Span> {
    let (mut said, mut from) = (Vec::new(), law.info.name_span.lo);
    for (i, _) in law.traces() {
        let of = law.params[i].span;
        said.push(Span { lo: from, hi: of.lo, ..law.info.span });
        from = of.hi;
    }
    said.push(Span { lo: from, ..law.info.span });
    said
}

/// The value of a constant that is a number, a text or a word: to give it a name says nothing else.
fn plain(p: &Program, d: DeclRef) -> Option<&str> {
    let DeclRef::Const(c) = d else { return None };
    let value = &p.constant(c).value;
    let is_plain = matches!(value.kind, ExprKind::Bool(_) | ExprKind::Int(_) | ExprKind::Num(_) | ExprKind::Text(_));
    is_plain.then(|| p.snippet(value.span))
}

/// A text with the value of each such constant for its name.
pub(super) fn with_values(p: &Program, span: Span) -> String {
    with_edits(p, span, std::iter::empty())
}

/// The same with these texts in their places, which hold no name.
pub(super) fn with_edits<'e>(p: &Program, span: Span, edits: impl Iterator<Item = &'e (Span, String)>) -> String {
    let named = p.names_in(span).filter_map(|n| match n.to {
        NameTarget::Decl(d) => plain(p, d).map(|value| (n.span, value)),
        _ => None,
    });
    let mut all: Vec<(Span, &str)> = named.chain(edits.map(|(at, text)| (*at, text.as_str()))).collect();
    all.sort_by_key(|(at, _)| at.lo);
    let (mut out, mut from) = (String::new(), span.lo);
    for (at, text) in all {
        out += p.snippet(Span { lo: from, hi: at.lo, ..span });
        out += text;
        from = at.hi;
    }
    out + p.snippet(Span { lo: from, ..span })
}

/// Whether `new` has every item of `old`, in the same order.
fn has_all(old: &[Expr], new: &[Expr], is_same: &dyn Fn(&Expr, &Expr) -> bool) -> bool {
    let mut left = old.iter().peekable();
    for item in new {
        left.next_if(|was| is_same(was, item));
    }
    left.next().is_none()
}

/// `a` and `b` of `a and b`.
fn parts(e: &Expr) -> Vec<&Expr> {
    match &e.kind {
        ExprKind::Binary(BinOp::And, a, b) => [parts(a), parts(b)].concat(),
        _ => vec![e],
    }
}

/// The steps of a test of the old program among those of one of the new.
struct Steps<'f, 'a> {
    finder: &'f Finder<'a>,
    /// One of them expects another value.
    is_other: Cell<bool>,
}

impl Steps<'_, '_> {
    fn program(&self, which: Which) -> &Program {
        self.finder.pairs.program(which)
    }

    fn is_same(&self, a: Span, b: Span) -> bool {
        self.finder.says_the_same(a, b)
    }

    /// Whether every step of `old` is one of `new` too, in the same order and as deep. What is new between them only names
    /// or asks something: what changes the world would lead elsewhere. `is_last`: nothing comes after the two, so any step
    /// may follow there.
    fn are_in(&self, old: &[&Stmt], new: &[&Stmt], is_last: bool) -> bool {
        let mut left = old.iter().peekable();
        for step in new {
            match left.peek() {
                Some(next) if self.covers(next, step) => {
                    left.next();
                }
                None if is_last => return true,
                _ if self.leads_nowhere(step) => {}
                _ => return false,
            }
        }
        left.next().is_none()
    }

    fn leads_nowhere(&self, step: &Stmt) -> bool {
        about::leads_nowhere(self.program(Which::New), step, &|d| !self.finder.helpers[1].does_something(d))
    }

    /// No rule that writes is named there.
    fn only_asks(&self, span: Span) -> bool {
        let helpers = &self.finder.helpers[1];
        !self
            .program(Which::New)
            .names_in(span)
            .any(|n| matches!(n.to, NameTarget::Decl(d) if helpers.does_something(d)))
    }

    fn covers(&self, a: &Stmt, b: &Stmt) -> bool {
        let inside = |x: &Block, y: &Block| {
            self.are_in(&x.stmts.iter().collect::<Vec<_>>(), &y.stmts.iter().collect::<Vec<_>>(), false)
        };
        self.is_same(a.span, b.span)
            || match (&a.kind, &b.kind) {
                (StmtKind::For { var: x, iter: xs, body }, StmtKind::For { var: y, iter: ys, body: more }) => {
                    // One item more changes nothing for the others where its steps lead nowhere.
                    let has_more = match (&xs.kind, &ys.kind) {
                        (ExprKind::List(old), ExprKind::List(new)) => {
                            has_all(old, new, &|a, b| self.is_same(a.span, b.span))
                                && more.stmts.iter().all(|s| self.leads_nowhere(s))
                        }
                        _ => false,
                    };
                    x == y && (has_more || self.is_same(xs.span, ys.span)) && inside(body, more)
                }
                (StmtKind::If { cond: x, then, els: None }, StmtKind::If { cond: y, then: more, els: None }) => {
                    self.is_same(x.span, y.span) && inside(then, more)
                }
                (StmtKind::Assert(x), StmtKind::Assert(y)) => self.expects(x, y),
                (StmtKind::Expect { subject: x, expect: was }, StmtKind::Expect { subject: y, expect }) => {
                    let is_value = match (was, expect) {
                        // What the program is held against is not given up for a number.
                        (Expect::Value(was), Expect::Value(now)) => self.are_values(was, now),
                        (Expect::Fail(_), Expect::Value(now)) => self.finder.is_closed(Which::New, now.span),
                        // By the name alone any data will do.
                        (Expect::Fail(was), Expect::Fail(now)) => was.args.is_empty() || !now.args.is_empty(),
                        (Expect::Value(was), Expect::Fail(_)) => self.finder.is_closed(Which::Old, was.span),
                    };
                    self.is_same(x.span, y.span) && is_value && self.other()
                }
                _ => false,
            }
    }

    /// Whether each thing that `x` asks for `y` asks for too, in the same order, beside what more it asks.
    fn expects(&self, x: &Expr, y: &Expr) -> bool {
        let (old, new) = (parts(x), parts(y));
        let mut left = old.iter().peekable();
        for part in new {
            match left.peek() {
                Some(next) if self.expects_one(next, part) => {
                    left.next();
                }
                _ if self.only_asks(part.span) => {}
                _ => return false,
            }
        }
        left.next().is_none()
    }

    /// Two conditions that ask the same, or ask the same thing and expect another value of it.
    fn expects_one(&self, x: &Expr, y: &Expr) -> bool {
        if self.is_same(x.span, y.span) {
            return true;
        }
        match (&x.kind, &y.kind) {
            (ExprKind::Compare(a, was), ExprKind::Compare(b, now)) => match (&was[..], &now[..]) {
                ([(CmpOp::Eq, was)], [(CmpOp::Eq, now)]) => {
                    self.is_same(a.span, b.span)
                        && !self.finder.is_closed(Which::New, b.span)
                        && self.are_values(was, now)
                        && self.other()
                }
                _ => false,
            },
            _ => false,
        }
    }

    fn are_values(&self, was: &Expr, now: &Expr) -> bool {
        self.finder.is_closed(Which::Old, was.span) && self.finder.is_closed(Which::New, now.span)
    }

    fn other(&self) -> bool {
        self.is_other.set(true);
        true
    }
}
