//! `E-VACUOUS` for a length of time that no trace of a law came to: what a program does after four days is not seen in
//! traces that end in less than one, and the law is as green with a mistake there as without.

use super::no_law::names;
use super::reads::Reads;
use crate::Loaded;
use spec_lang_cache::{Store, Tested};
use spec_lang_diag::Diag;
use spec_lang_engine::machine::clock::Waits;
use spec_lang_engine::machine::policy::Timers;
use spec_lang_engine::{Interp, Value};
use spec_lang_ir::num::{Suffix, time_text};
use spec_lang_ir::refs::{RefKind, Target, refs_of};
use spec_lang_ir::visit::{exprs_of, walk_expr};
use spec_lang_ir::*;
use spec_lang_syntax::Span;
use spec_lang_testing::{Came, Check, CheckResult, Config, Evidence, MOST_DUE, Runner, Status, checks, place};
use spec_lang_types::{Checked, Member, Type};
use spec_lang_wire::Json;
use std::collections::{BTreeMap, BTreeSet};

const MINUTE: i128 = 60_000_000_000;
/// The units in which a reader is told how long traces last.
const UNITS: [(i128, &str); 6] =
    [(1_440 * MINUTE, "d"), (60 * MINUTE, "h"), (MINUTE, "min"), (MINUTE / 60, "s"), (1_000_000, "ms"), (1, "ns")];

/// Somewhere a program asks whether so much time has passed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Age {
    /// Where it is asked: a law, a `fn`, a rule or a flow.
    by: DeclRef,
    lasts: i128,
    /// The comparison, or the edge that time takes.
    whole: Span,
    /// Where a run says which way it went.
    at: Span,
    /// The length, as it is written. `None` for an edge.
    length: Option<Span>,
}

/// A law that passed, and the ages that its traces were too short for.
struct Short<'t> {
    law: LawId,
    result: &'t CheckResult,
    lasted: i128,
    own: Vec<Age>,
    /// Of what the rules do that it runs, with the states that it reads.
    of_rules: Vec<Age>,
    /// Its rules ask about times, so that something happens once one is over.
    rules_ask: bool,
}

/// The laws of `tested` that ask about a time that none of their traces came to, those that miss the same thing in the
/// rules together. The clock of a trace may stand far before it: a move of it ends after [`MOST_DUE`] things.
///
/// What a rule does after its time is seen once the traces of any law get there. Where only some checks ran, which
/// `is_whole` denies, nobody knows whether one does.
pub(super) fn ages(
    loaded: &Loaded<Checked>,
    tested: &Tested,
    is_whole: bool,
    config: Config,
    store: &Store,
) -> Vec<Diag> {
    let clocks = Clocks::of(&loaded.program);
    let mut short = clocks.short(tested);
    let answers = seen(loaded, &short, config, store);
    let mut came_to: Vec<Age> = Vec::new();
    for (law, seen) in short.iter_mut().zip(answers) {
        came_to.extend(law.ages().zip(&seen).filter(|(_, seen)| **seen).map(|(age, _)| *age));
        let mut seen = seen.into_iter();
        let mut is_missed = |_: &Age| !seen.next().unwrap_or(false);
        law.own.retain(&mut is_missed);
        law.of_rules.retain(&mut is_missed);
        // Where the rules have done all that they do in time, the law allows them more than they take. What it asks of the
        // clock alone no rule holds back.
        if law.rules_ask && law.of_rules.is_empty() {
            let alone = clocks.alone(&loaded.program.prog.law(law.law).body);
            law.own.retain(|age| alone.contains(&age.whole));
        }
    }
    short.retain(|law| !law.own.is_empty() || is_whole && law.of_rules.iter().any(|age| !came_to.contains(age)));
    let mut found: Vec<Vec<Short<'_>>> = Vec::new();
    for law in short {
        let like = found.iter_mut().find(|all| !law.of_rules.is_empty() && all[0].of_rules == law.of_rules);
        match like {
            Some(all) => all.push(law),
            None => found.push(vec![law]),
        }
    }
    found.iter().filter_map(|all| too_short(&loaded.program, all)).collect()
}

/// Of each age of each law whether its traces came to both sides of it all the same: what is compared may be no time that
/// passes, or lie ahead. Only a run that notes its choices knows, so each law is asked once more.
fn seen(loaded: &Loaded<Checked>, short: &[Short<'_>], config: Config, store: &Store) -> Vec<Vec<bool>> {
    if short.is_empty() {
        return Vec::new();
    }
    let (p, index) = (&loaded.program.prog, loaded.index());
    let settings = format!("{:?}", Config { jobs: 1, digests: false, ..config });
    let written = index.program().hash;
    let mut from = vec![b"ages".as_slice(), settings.as_bytes(), &written.0];
    // The answers stand in the order of the ages, which is that of the source.
    let asked: Vec<String> = short.iter().flat_map(|law| [law.result.name.clone(), law.asks(p)]).collect();
    from.extend(asked.iter().map(String::as_bytes));
    let read = |j: &Json| j.as_arr()?.iter().map(Json::as_bool).collect::<Option<Vec<bool>>>();
    if let Some(known) = store.known(&from).as_ref().and_then(|j| j.as_arr()?.iter().map(read).collect()) {
        return known;
    }
    let seen: Vec<Vec<bool>> = short
        .iter()
        .map(|law| {
            let mut runner = Runner::watching(&loaded.program, Config { digests: false, ..config });
            let came = runner.came_of_traces(law.law);
            law.ages().map(|age| age.is_seen(&came)).collect()
        })
        .collect();
    store.keep(&from, seen.iter().map(|law| law.iter().map(|b| Json::from(*b)).collect::<Json>()).collect::<Json>());
    seen
}

impl Short<'_> {
    fn ages(&self) -> impl Iterator<Item = &Age> {
        self.own.iter().chain(&self.of_rules)
    }

    /// Each with where it stands.
    fn asks(&self, p: &Program) -> String {
        self.ages().map(|age| age.shown(p)).collect::<Vec<_>>().join(", ")
    }
}

impl Age {
    fn is_seen(&self, came: &Came) -> bool {
        match self.length {
            None => came.choices.get(&place(self.at)).is_some_and(|ways| ways.yes),
            Some(_) => came.parts.get(&place(self.at)).is_some_and(|ways| ways.yes && ways.no),
        }
    }

    /// "`now() < used[door] + stay` in `take`"
    fn shown(&self, p: &Program) -> String {
        format!("`{}` in `{}`", p.snippet(self.whole), p.info(self.by).name)
    }

    /// As the program says it: `stay`, `4d`.
    fn written(&self, p: &Program) -> String {
        self.length.map_or_else(|| time_text(self.lasts), |length| p.snippet(length).to_string())
    }

    /// `4d`, "`stay` (4d)".
    fn told(&self, p: &Program) -> String {
        let (written, lasts) = (self.written(p), time_text(self.lasts));
        if written.starts_with(|c: char| c.is_ascii_digit()) { written } else { format!("`{written}` ({lasts})") }
    }
}

/// What a program says of time, as far as its text shows it.
struct Clocks<'p> {
    p: &'p Program,
    program: &'p Checked,
    reads: Reads<'p>,
    /// The constants that are a length.
    lengths: BTreeMap<ConstId, i128>,
}

impl<'p> Clocks<'p> {
    fn of(program: &'p Checked) -> Self {
        let p = &program.prog;
        let reads = Reads::of(program);
        let consts = reads.own.iter().filter_map(|d| if let DeclRef::Const(c) = d { Some(*c) } else { None });
        let is_time = |c: &ConstId| matches!(program.typed.ty(&p.constant(*c).value), Some(Type::Time));
        let consts: Vec<ConstId> = consts.filter(is_time).collect();
        // One that has no value fails where it is read.
        let mut it = Interp::new(program).ok().filter(|_| !consts.is_empty());
        let mut value = |c: ConstId| match it.as_mut()?.eval_closed(&p.constant(c).value) {
            Ok(Value::Time(t)) => Some((c, t)),
            _ => None,
        };
        let lengths = consts.into_iter().filter_map(&mut value).collect();
        Clocks { p, program, reads, lengths }
    }

    /// The laws that passed on traces in which time passes, but less than they or their rules ask about.
    fn short<'t>(&self, tested: &'t Tested) -> Vec<Short<'t>> {
        let p = self.p;
        if self.lengths.is_empty() && p.lengths().is_empty() {
            return Vec::new();
        }
        let all: BTreeMap<String, Check> = checks(p).into_iter().map(|c| (c.name(p), c)).collect();
        let mut laws: Vec<Short<'t>> = Vec::new();
        for result in tested.report.checks.iter().filter(|c| c.status == Status::Pass) {
            if let (Some(Check::Law(l)), Evidence::Traces(traces)) = (all.get(&result.name), &result.evidence)
                && traces.lasted > 0
                && p.law(*l).traces().any(|(_, set)| p.is_timed(set))
            {
                let (own, of_rules) = (self.of_law(*l), self.of_rules(*l));
                let rules_ask = !of_rules.is_empty();
                laws.push(Short { law: *l, result, lasted: traces.lasted, own, of_rules, rules_ask });
            }
        }
        let far = laws.iter().flat_map(|law| law.of_rules.iter().filter(|age| age.lasts <= law.lasted));
        let far: Vec<Age> = far.copied().collect();
        for law in &mut laws {
            let is_late = |age: &Age| age.lasts > law.lasted;
            law.own.retain(is_late);
            law.of_rules.retain(is_late);
        }
        laws.retain(|law| !law.own.is_empty() || law.of_rules.iter().any(|age| !far.contains(age)));
        laws
    }

    /// The ages in the law and in the `fn`s that it calls.
    fn of_law(&self, l: LawId) -> Vec<Age> {
        self.reads.reached(DeclRef::Law(l), false).into_iter().flat_map(|d| self.compared(d, None)).collect()
    }

    /// The comparisons in the body of a law that hold of each of its worlds and steps, whatever else is so there, and that are
    /// of the clock with what is written beside it: `s.at < 4d`.
    fn alone(&self, e: &Expr) -> Vec<Span> {
        match &e.kind {
            ExprKind::Binary(BinOp::And, l, r) => [self.alone(l), self.alone(r)].concat(),
            ExprKind::Method { recv, name, args } if name == "all" && self.is_of_trace(recv) => {
                let Some(ExprKind::Lambda(asks)) = args.first().map(|a| &a.value.kind) else { return Vec::new() };
                if let LambdaBody::Expr(body) = &self.p.lambda(*asks).body { self.alone(body) } else { Vec::new() }
            }
            ExprKind::Compare(first, rest) => {
                let mut sides = std::iter::once(&**first).chain(rest.iter().map(|(_, e)| e));
                sides.all(|e| self.is_written(e) || self.is_clock(e)).then_some(e.span).into_iter().collect()
            }
            _ => Vec::new(),
        }
    }

    /// `t.steps`, `s.at`.
    fn is_of_trace(&self, e: &Expr) -> bool {
        matches!(self.program.typed.member(e), Some(Member::Trace))
    }

    /// `s.at`, `w.at - 1min`.
    fn is_clock(&self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Prop { name, .. } => name == "at" && self.is_of_trace(e),
            ExprKind::Binary(BinOp::Add | BinOp::Sub, l, r) => self.is_clock(l) && self.is_written(r),
            _ => false,
        }
    }

    /// The ages in what the traces of the law run and that writes a state it reads, and the edges that a record of one of
    /// these takes by itself.
    fn of_rules(&self, l: LawId) -> Vec<Age> {
        let (p, read) = (self.p, self.reads.by(l));
        let is_read = |to: Target| matches!(to, Target::Decl(DeclRef::State(s)) if read.contains(&s));
        let mut runs = BTreeSet::new();
        for r in p.law(l).traces().flat_map(|(_, set)| p.caused_by(set)) {
            let all = self.reads.reached(DeclRef::Rule(r), true);
            if all.iter().any(|d| refs_of(p, *d).iter().any(|r| r.kind == RefKind::Writes && is_read(r.to))) {
                runs.extend(all);
            }
        }
        let set = runs.iter().filter_map(|d| self.added(*d)).max_by_key(|(lasts, _)| *lasts);
        let mut out: Vec<Age> = runs.into_iter().flat_map(|d| self.compared(d, set)).collect();
        for stand in p.stands().iter().filter(|s| read.contains(&s.state)) {
            out.extend(p.flow(stand.flow).edges.iter().filter_map(|e| {
                Some(Age { by: DeclRef::Flow(stand.flow), lasts: e.after?, whole: e.span, at: e.span, length: None })
            }));
        }
        out
    }

    /// The longest length that `d` adds to a time: `due = now() + 14d`.
    fn added(&self, d: DeclRef) -> Option<(i128, Span)> {
        let mut most: Option<(i128, Span)> = None;
        for e in exprs_of(self.p, d) {
            walk_expr(self.p, e, &mut |x| {
                if let ExprKind::Binary(BinOp::Add, l, r) = &x.kind
                    && !self.is_written(x)
                    && let Some(one) = self.longest(l).or_else(|| self.longest(r))
                    && most.is_none_or(|(most, _)| one.0 > most)
                {
                    most = Some(one);
                }
            });
        }
        most
    }

    /// The comparisons of `d` of a time with one that a length was added to, or of a length of time with one that is
    /// written there: `now() < since + 4d`, `now() - since > stay`. Of one with the clock that names no length,
    /// `now() >= due`, it is `set`.
    fn compared(&self, d: DeclRef, set: Option<(i128, Span)>) -> Vec<Age> {
        let mut out = Vec::new();
        for e in exprs_of(self.p, d) {
            walk_expr(self.p, e, &mut |x| {
                let ExprKind::Compare(first, rest) = &x.kind else { return };
                let mut left = &**first;
                for (op, right) in rest {
                    let sides = [left, right];
                    let is_time = sides.iter().any(|e| matches!(self.program.typed.ty(e), Some(Type::Time)));
                    let is_order = matches!(op, CmpOp::Lt | CmpOp::Le | CmpOp::Gt | CmpOp::Ge);
                    if is_time && is_order && !sides.iter().all(|e| self.is_written(e)) {
                        let longest = sides.iter().filter_map(|e| self.longest(e)).max_by_key(|(lasts, _)| *lasts);
                        let is_now = || sides.iter().any(|e| self.p.moves_with_the_clock(e).is_some());
                        let longest = longest.or_else(|| set.filter(|_| is_now()));
                        let age =
                            |(lasts, length)| Age { by: d, lasts, whole: x.span, at: right.span, length: Some(length) };
                        out.extend(longest.map(age));
                    }
                    left = right;
                }
            });
        }
        out
    }

    /// The longest length that `e` names.
    fn longest(&self, e: &Expr) -> Option<(i128, Span)> {
        let mut most: Option<(i128, Span)> = None;
        walk_expr(self.p, e, &mut |x| {
            let lasts = match &x.kind {
                ExprKind::Num(n) if matches!(n.suffix, Suffix::Time(_)) => n.whole().ok(),
                ExprKind::Const(c) => self.lengths.get(c).copied(),
                _ => None,
            };
            if let Some(lasts) = lasts.filter(|lasts| most.is_none_or(|(most, _)| *lasts > most)) {
                most = Some((lasts, x.span));
            }
        });
        most
    }

    /// Whether it is the same in every run.
    fn is_written(&self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Num(_) | ExprKind::Const(_) => true,
            ExprKind::Binary(_, l, r) => self.is_written(l) && self.is_written(r),
            _ => false,
        }
    }
}

/// The laws of `all` miss the same ages of the rules.
fn too_short(program: &Checked, all: &[Short<'_>]) -> Option<Diag> {
    let p = &program.prog;
    let law = all.iter().find(|law| !law.own.is_empty()).unwrap_or(all.first()?);
    let asks = if law.own.is_empty() { &law.of_rules } else { &law.own }.iter().max_by_key(|age| age.lasts)?;
    let first = law.of_rules.iter().min_by_key(|age| age.lasts).unwrap_or(asks);
    let who = if law.own.is_empty() { "what this law runs" } else { "this law" };
    let message = format!(
        "{who} asks about {}, and no trace gets there: each is shorter than {} in {}",
        asks.told(p),
        above(law.lasted),
        law.result.evidence
    );
    let mut d = Diag::warning("E-VACUOUS", asks.whole, message).with_decl(&law.result.decl);
    let went: Vec<String> = law.ages().map(|age| age.shown(p)).collect();
    d.notes.extend(names(went.into_iter(), 3).map(|went| format!("never seen to go both ways: {went}")));
    let others =
        all.iter().filter(|other| other.law != law.law).map(|other| format!("`{}`", p.law(other.law).info.name));
    let others: Vec<String> = others.collect();
    d.notes.extend(names(others.into_iter(), 5).map(|others| format!("no trace of {others} gets there either")));
    d.notes.extend(quickest(program, law.law).map(|timer| {
        format!("a move of the clock ends when {MOST_DUE} things have fallen due, and {timer} is one of them each time")
    }));
    let little = [(10 * MINUTE, "1min"), (MINUTE / 6, "1s")].into_iter().find(|(most, _)| law.lasted >= *most);
    let little = little.map_or("1ms", |(_, little)| little);
    Some(d.with_note(format!(
        "start the law where that time is almost over, `@given(<a test>)`: one that does what has to wait and ends with \
         `clock.advance({} - {little})`",
        first.written(p)
    )))
}

/// The timer that is due first of those that ring in the traces of the law: `every(1min)` of `send_back`.
fn quickest(program: &Checked, law: LawId) -> Option<String> {
    let p = &program.prog;
    let mut it = Interp::new(program).ok()?;
    it.machine.policy.timers = Timers::Only(p.law(law).traces().flat_map(|(_, set)| set.rules.clone()).collect());
    let due = it.due().ok()?;
    let Waits::Timer(rule, i) = &due.first()?.what else { return None };
    let rule = p.rule(*rule);
    let Trigger::Word { word, .. } = rule.triggers.get(*i as usize)? else { return None };
    Some(format!("`{}` of `{}`", p.snippet(word.span), rule.info.name))
}

/// `17h` of what is a little more than 16: the next whole number of a unit that a reader can compare.
fn above(nanos: i128) -> String {
    let (unit, symbol) = UNITS.into_iter().find(|(unit, _)| nanos >= 2 * unit).unwrap_or((1, "ns"));
    format!("{}{symbol}", nanos / unit + 1)
}
