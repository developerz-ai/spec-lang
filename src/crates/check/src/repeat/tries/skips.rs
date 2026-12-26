//! What the next try does not come to: a choice hangs on what a step behind it writes, so it is made otherwise then.

use super::super::last::Last;
use super::writes::Write;
use super::*;
use spec_lang_ir::program::SOME_TAG;
use spec_lang_ir::visit::{block_of, stmts_shallow};

/// What is done where one is chosen.
#[derive(Clone, Copy)]
pub(super) enum Part<'p> {
    Block(&'p Block),
    Expr(&'p Expr),
    Nothing,
}

/// What is done where a choice was made so.
#[derive(Clone)]
pub(super) struct Way<'p> {
    /// By what is written there the next try goes another way.
    of: Spot,
    why: Why,
    /// Where another one ended the body it is all that is behind the choice.
    part: Option<Part<'p>>,
    /// Another arm does something.
    is_either: bool,
    /// It is gone where an entry is found, and by nothing else that is written at `of`.
    is_found: bool,
    /// In how many tasks that call each other the choice stands.
    depth: usize,
}

impl<'p> Try<'_, 'p> {
    pub(super) fn on_condition(&mut self, cond: &'p Expr, then: Part<'p>, els: Part<'p>) -> Val {
        let mark = self.env.len();
        let Val { hangs: decides, there, .. } = self.expr(cond);
        let (yes, no) = self.asks_for(cond);
        let because = [((yes, no), there.0), ((no, yes), there.1)];
        let out = self.one_of_parts(&decides, &[then, els], &because, |_, _| {});
        self.env.truncate(mark);
        out
    }

    pub(super) fn on_match(&mut self, scrutinee: &'p Expr, arms: Vec<(&'p Pattern, Part<'p>)>) -> Val {
        let val = self.expr(scrutinee);
        // Whether there is a number is by which of them it is, and whether there is a record by that alone.
        let is_record = self.is_record(self.w.typed.ty(scrutinee));
        let cond = if is_record { val.hangs.clone() } else { val.hangs.clone().reckoned() };
        let (patterns, parts): (Vec<_>, Vec<_>) = arms.into_iter().unzip();
        let there = if patterns.iter().all(|x| self.is_plain(x)) { val.there } else { There::default() };
        let because: Vec<_> = patterns.iter().map(|x| (self.wants(x), self.finds(x, there))).collect();
        self.one_of_parts(&cond, &parts, &because, |t, i| t.bind(patterns[i], &val))
    }

    /// Whether `pattern` asks for nothing but whether there is one, or whether it is so.
    pub(super) fn is_plain(&self, pattern: &Pattern) -> bool {
        let is_any = |x: &Pattern| matches!(x, Pattern::Wild | Pattern::Bind(..));
        match pattern {
            Pattern::Variant { ty, args, .. } => *ty == self.p.option_type && args.iter().all(|x| is_any(&x.pattern)),
            Pattern::Value(x) => matches!(x.kind, ExprKind::Bool(_)),
            _ => is_any(pattern),
        }
    }

    /// Whether an entry is surely there where `pattern` fits what says so by `there`.
    pub(super) fn finds(&self, pattern: &Pattern, there: There) -> bool {
        match pattern {
            Pattern::Variant { ty, tag, .. } if *ty == self.p.option_type && *tag == SOME_TAG => there.0,
            Pattern::Variant { ty, .. } if *ty == self.p.option_type => there.1,
            Pattern::Value(Expr { kind: ExprKind::Bool(is), .. }) => {
                if *is {
                    there.0
                } else {
                    there.1
                }
            }
            _ => false,
        }
    }

    /// Reads the one at `i` of `parts`, of which `cond` decides; `is_found`: where an entry is there.
    pub(super) fn way(&mut self, cond: &Hangs, parts: &[Part<'p>], i: usize, is_found: bool) -> Val {
        let ways = self.ways.len();
        let way = self.way_of(cond, parts, i);
        self.ways.extend(way.map(|x| Way { is_found, ..x }));
        let out = match parts[i] {
            Part::Block(b) => {
                self.block(b);
                Val::default()
            }
            Part::Expr(x) => self.expr(x),
            Part::Nothing => Val::default(),
        };
        // One that ended the body in there is behind it still.
        if self.ways.get(ways).is_some_and(|x| x.part.is_some()) {
            self.ways.remove(ways);
        }
        out
    }

    /// One of `parts` is done, as `cond` decides, each with what [`Try::arm_of`] is told of it, whether an entry is there then,
    /// and what it does first.
    fn one_of_parts(
        &mut self,
        cond: &Hangs,
        parts: &[Part<'p>],
        because: &[((bool, bool), bool)],
        mut first: impl FnMut(&mut Self, usize),
    ) -> Val {
        let done = self.behind.len();
        let fork = self.fork();
        let read = |(i, (because, is_found)): (usize, &((bool, bool), bool))| {
            self.arm_of(&fork, cond, *because, |t| {
                first(t, i);
                t.way(cond, parts, i, *is_found)
            })
        };
        let ends: Vec<_> = because.iter().enumerate().map(read).collect();
        // Who comes behind the choice has not taken those that end the body, or that may.
        let gone: Vec<_> = (0..ends.len()).filter(|i| ends[*i].1.left.is_some() || self.may_end(parts[*i])).collect();
        let is_some_gone = !gone.is_empty() && ends.iter().any(|x| x.1.left.is_none());
        if is_some_gone || parts.iter().any(|x| self.does(*x)) {
            self.has_turned(cond, done);
        }
        if is_some_gone {
            let is_either = gone.iter().any(|i| self.does(parts[*i]));
            let is_found = (0..ends.len()).all(|i| because[i].1 || ends[i].1.left.is_some());
            let way = self.way_of(cond, parts, 0);
            self.ways.extend(way.map(|x| Way { part: None, is_either, is_found, ..x }));
        }
        self.one_of(fork, cond, ends)
    }

    /// `orders[id] else fail Gone`: whoever comes behind it has found `val`, which was read at `at`.
    pub(super) fn goes_on_with(&mut self, val: &Val, at: Span) {
        let there = val.spot.clone().map(|x| Spot { fields: Vec::new(), of: Of::One, ..x });
        let found = self.own_value(Val::default(), there, at);
        let way = self.way_of(&found.hangs, &[Part::Nothing], 0);
        self.ways.extend(way.map(|x| Way { part: None, is_found: true, ..x }));
    }

    /// `@guard(cond else Gone)` of the task itself, which each try asks anew: whoever comes to the body has found it so.
    pub(super) fn own_guard(&mut self, cond: &'p Expr) {
        let mut found = Val::default();
        self.one_look(|t| found = t.expr(cond));
        let way = self.way_of(&found.hangs, &[Part::Nothing], 0);
        self.ways.extend(way.map(|x| Way { part: None, is_found: found.there.0, ..x }));
    }

    /// Whether one of the first `done` steps was done since that was read by which `cond` decides.
    fn has_turned(&mut self, cond: &Hangs, done: usize) {
        let read = self.read.borrow();
        let of = cond.own.and_then(|why| read.iter().find(|(at, _)| *at == why.at));
        let Some((at, spot)) = of.filter(|(_, spot)| self.assumed == 0 && spot.behind < done) else { return };
        let is_since = |x: &&writes::Site| self.behind[spot.behind..done].contains(&x.at);
        let by = self.sites.iter().filter(is_since).find(|x| x.writes.iter().any(|w| w.touches(spot)));
        if let Some(writes::Site { rule, at: step, .. }) = by {
            let why = Why::may(What::State(spot.state), *at);
            self.again.push(Again { rule: *rule, at: *step, why, does: Does::Turns { is_either: false } });
        }
    }

    /// What the one at `i` does.
    fn way_of(&self, cond: &Hangs, parts: &[Part<'p>], i: usize) -> Option<Way<'p>> {
        let why = cond.own.filter(|_| self.is_task())?;
        let of = self.read.borrow().iter().find(|(at, _)| *at == why.at)?.1.clone();
        let is_either = parts.iter().enumerate().any(|(k, x)| k != i && self.does(*x));
        // Where another one may end the body, the next try that takes it does not come to what is behind the choice either.
        let is_all = parts.iter().enumerate().any(|(k, x)| k != i && self.may_end(*x));
        let part = (!is_all).then_some(parts[i]);
        Some(Way { of, why, part, is_either, is_found: false, depth: self.calls.len() })
    }

    /// Whether the body may end there, by a `return` or a `fail` in it.
    fn may_end(&self, part: Part<'p>) -> bool {
        let block = match part {
            Part::Block(b) => Some(b),
            Part::Expr(x) => block_of(self.p, x),
            Part::Nothing => None,
        };
        let mut found = false;
        let is_end = |s: &Stmt| match &s.kind {
            StmtKind::Return(_) => true,
            StmtKind::Expr(x) => matches!(x.kind, ExprKind::Fail(_)),
            _ => false,
        };
        block.into_iter().for_each(|b| stmts_shallow(b, &mut |s| found |= is_end(s)));
        found
    }

    /// Whether a step stands there.
    fn does(&self, part: Part<'p>) -> bool {
        let mut found = false;
        let mut look = |x: &'p Expr| {
            found |= matches!(&x.kind, ExprKind::Call { callee: Callee::Rule(_) | Callee::Effect(_), .. })
                || matches!(x.kind, ExprKind::Start { .. } | ExprKind::Emit { .. });
        };
        match part {
            Part::Block(b) => walk_block(self.p, b, &mut look),
            Part::Expr(x) => walk_expr(self.p, x, &mut look),
            Part::Nothing => {}
        }
        found
    }

    /// The step `rule` at `at` writes that: whether the next try goes another way where this one had something left to do.
    pub(super) fn turns(&mut self, rule: RuleId, at: Span, writes: &[Write]) {
        let turned = |x: &&Way<'p>| {
            let is_it = |w: &Write| w.touches(&x.of) && !(x.is_found && w.leaves_one(&x.of));
            writes.iter().any(is_it)
        };
        let last = Last { p: self.p, fails: self.w.fails };
        // Of the task and of each that is called: whether something may fail behind the step that is done there.
        let is_open = |depth: usize| {
            let of = depth.checked_sub(1).map_or(self.task, |i| self.calls[i].1);
            !last.is(self.p.rule(of), self.calls.get(depth).map_or(at, |x| x.0))
        };
        let is_open_below = |depth: usize| (depth..=self.calls.len()).any(is_open);
        let is_left = |x: &Way<'p>| match x.part {
            Some(part) => {
                let at = self.calls.get(x.depth).map_or(at, |x| x.0);
                let is_last = match part {
                    Part::Block(b) => last.is_of(b, at),
                    Part::Expr(x) => last.is_in(x, at),
                    Part::Nothing => true,
                };
                !is_last || is_open_below(x.depth + 1)
            }
            None => is_open_below(x.depth),
        };
        let wrong = |x: &Way<'p>| {
            let is_either = x.is_either && is_open_below(0);
            (is_either || is_left(x)).then_some((x.why, is_either))
        };
        let found = self.ways.iter().filter(turned).find_map(wrong).filter(|_| self.assumed == 0);
        if let Some((why, is_either)) = found {
            self.again.push(Again { rule, at: self.at(at), why, does: Does::Turns { is_either } });
        }
    }
}
