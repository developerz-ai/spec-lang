//! One red check, and the edits that are tried on what it calls.

use super::{Among, LOT, ONE, OTHERS, STEPS};
use crate::Loaded;
use crate::test::{Trial, is_red, like};
use spec_lang_cache::{self as runs, Runs};
use spec_lang_diag::contract::{self, Cost, Effect, Fix};
use spec_lang_diag::{Diag, Edit};
use spec_lang_ir::visit::{walk_expr, walk_stmts_in_expr};
use spec_lang_ir::{DeclRef, ExprKind, StmtKind};
use spec_lang_mutate::{Mutant, Op, repairs, wanted};
use spec_lang_syntax::Span;
use spec_lang_testing::{Allowance, Came, Check, Config, Runner, Status, checks, place};
use spec_lang_types::Checked;
use std::cmp::Reverse;
use std::collections::BTreeSet;

/// Edits with which the check itself passes that are held against the other checks.
const HELD: usize = 6;
/// Edits that are tried for one red check.
const EDITS: usize = 64;

/// A fix, and the checks that were red and are not with it.
pub(super) struct Mended {
    pub(super) fix: Fix,
    pub(super) mends: Vec<String>,
}

pub(super) struct Mending<'a> {
    trial: &'a Trial<'a>,
    check: Check,
    /// What it comes to as the program is, up to the run that breaks it.
    came: Came,
    /// What it may take with one edit.
    one: Allowance,
    /// The checks that may be red with an edit, because they are without it.
    red_before: &'a BTreeSet<&'a str>,
}

impl<'a> Mending<'a> {
    pub(super) fn of(trial: &'a Trial<'a>, check: Check, red_before: &'a BTreeSet<&'a str>) -> Self {
        let mut unchanged = Runner::tracing(&trial.base.program, trial.config, ONE);
        let came = unchanged.check(check).came;
        Mending { trial, check, came, one: like(unchanged.longest(), ONE), red_before }
    }

    /// The fixes, those first after which the most is green, and what it took to find them.
    pub(super) fn fixes(&self, among: Among<'_>, jobs: usize) -> (Vec<Mended>, Cost) {
        let edits = self.edits(among);
        let most = if matches!(among, Among::All) { 3 } else { 1 };
        let mut cost = Cost::default();
        let mut held = Vec::new();
        let mut tried = 0;
        for lot in edits[..edits.len().min(EDITS)].chunks(LOT) {
            if held.len() >= HELD || cost.steps >= STEPS {
                break;
            }
            tried += lot.len();
            for (m, (mends, ran)) in lot.iter().zip(Trial::each(lot, jobs, |m| self.mends(m))) {
                ran.add_to(&mut cost, !mends);
                held.extend(mends.then_some(m));
            }
        }
        let mut untried = edits.len() - tried + held.len();
        let mut fixes: Vec<Mended> = Vec::new();
        for few in held.chunks(most) {
            if fixes.len() >= most {
                break;
            }
            untried -= few.len();
            for (fix, ran) in Trial::each(few, jobs, |m| self.fix(m)) {
                ran.add_to(&mut cost, fix.is_none());
                fixes.extend(fix);
            }
        }
        cost.untried += u32::try_from(untried).unwrap_or(u32::MAX);
        fixes.sort_by_key(|f| Reverse(f.fix.checked.green));
        fixes.truncate(most);
        (fixes, cost)
    }

    fn edits(&self, among: Among<'_>) -> Vec<Mutant> {
        let p = &self.trial.base.program.prog;
        let is_among = |d: &DeclRef| match among {
            Among::All => true,
            Among::Changed(names) => names.contains(&p.qualified(p.info(*d))),
        };
        let reached = self.reached().into_iter().filter(is_among);
        reached.flat_map(|d| repairs(p, d)).filter(|m| self.was_asked(m)).collect()
    }

    /// The program's own `fn`s and rules that the check calls, the one it called last first: what is wrong at the end
    /// of a run is seldom far from there.
    pub(super) fn reached(&self) -> Vec<DeclRef> {
        let p = &self.trial.base.program.prog;
        let last = |d: DeclRef| {
            let guards = if let DeclRef::Rule(r) = d { &p.rule(r).guards[..] } else { &[] };
            let places = std::iter::once(p.info(d).name_span).chain(guards.iter().map(|g| g.cond.span));
            places.filter_map(|at| Some(self.came.choices.get(&place(at))?.last)).max()
        };
        let mut called: Vec<(Reverse<u64>, DeclRef)> = p.own().filter_map(|d| Some((Reverse(last(d)?), d))).collect();
        called.sort_by_key(|(last, _)| *last);
        called.into_iter().map(|(_, d)| d).collect()
    }

    /// Whether a run came to the place of an edit, as far as the arms of a `match` say.
    fn was_asked(&self, m: &Mutant) -> bool {
        let p = &self.trial.base.program.prog;
        let mut asked = true;
        let body = match m.decl {
            DeclRef::Fn(f) => p.func(f).body.expr(),
            DeclRef::Rule(r) => p.rule(r).body.expr(),
            _ => None,
        };
        let inside = |at: Span| at.lo <= m.span.lo && m.span.hi <= at.hi;
        let mut arm = |whole: Span, value: Span| {
            asked &= !inside(value) || self.came.choices.contains_key(&place(whole));
        };
        body.into_iter().for_each(|body| {
            walk_expr(p, body, &mut |e| {
                if let ExprKind::Match { arms, .. } = &e.kind {
                    arms.iter().for_each(|a| arm(a.span, a.value.span));
                }
            });
            walk_stmts_in_expr(p, body, &mut |s| {
                if let StmtKind::Match { arms, .. } = &s.kind {
                    arms.iter().for_each(|a| arm(a.span, a.body.span));
                }
            });
        });
        asked
    }

    /// Whether the check passes with the edit.
    pub(super) fn mends(&self, m: &Mutant) -> (bool, Spent) {
        let nothing = (false, Spent::default());
        let Some(mended) = self.trial.load(m) else { return nothing };
        let p = &mended.program.prog;
        let name = self.check.name(&self.trial.base.program.prog);
        let Some(check) = checks(p).into_iter().find(|c| c.name(p) == name) else { return nothing };
        let mut runs = self.trial.runs(&mended, self.trial.config, self.one);
        (runs.check(check).status == Status::Pass, Spent::of(&runs))
    }

    /// Whether a law holds of the program with the edit because a rule that let somebody call it refuses everybody now.
    fn does_less(&self, mended: &Loaded<Checked>) -> bool {
        let Check::Law(l) = self.check else { return false };
        // The edit is inside a body, so the tables are the same.
        let accepts =
            |loaded: &Loaded<Checked>| Runner::allowed(&loaded.program, self.trial.config, self.one).accepts(l);
        !accepts(self.trial.base).is_subset(&accepts(mended))
    }

    /// The edit as a fix, unless it breaks something that held.
    fn fix(&self, m: &Mutant) -> (Option<Mended>, Spent) {
        let Some(mended) = self.trial.load(m) else { return (None, Spent::default()) };
        let q = &mended.program.prog;
        let mut runs = self.trial.runs(&mended, few(self.trial.config), OTHERS);
        if self.does_less(&mended) {
            return (None, Spent::default());
        }
        let (mut checked, mut mends) = (contract::Checked::default(), Vec::new());
        for check in self.trial.touched(&mended) {
            let result = runs.check(check);
            if !is_red(&result) {
                checked.green += 1;
                mends.extend(Some(result.name).filter(|name| self.red_before.contains(name.as_str())));
            } else if self.red_before.contains(result.name.as_str()) {
                checked.red += 1;
            } else {
                return (None, Spent { undecided: runs.ran_out(), ..Spent::of(&runs) });
            }
        }
        let p = &self.trial.base.program.prog;
        let fix = Fix {
            does: format!("`{}` for `{}` in {}", m.text, m.was(p), q.qualified(q.info(m.decl))),
            edits: vec![Edit { span: m.span, text: m.text.clone() }],
            effect: Effect::Unknown,
            checked,
        };
        (Some(Mended { fix, mends }), Spent::of(&runs))
    }
}

impl Mending<'_> {
    /// To ask for what the program gives turns a check green as well, and says that the program was right.
    pub(super) fn tempting(&self, d: &Diag) -> Option<Fix> {
        let p = &self.trial.base.program.prog;
        let wanted = wanted(p, self.check.decl(), d.span?)?;
        let m = Mutant { op: Op::Denial, decl: self.check.decl(), span: wanted, text: d.found.clone()? };
        self.mends(&m).0.then(|| Fix {
            does: format!("the example asks for `{}`", m.text),
            edits: vec![Edit { span: m.span, text: m.text.clone() }],
            effect: Effect::Weakens,
            checked: contract::Checked { green: 1, ..contract::Checked::default() },
        })
    }
}

/// What it took to try one edit.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Spent {
    checks: runs::Cost,
    pub(super) steps: u64,
    /// Whether a check had too few steps to say whether the edit breaks it.
    undecided: bool,
}

/// What is asked of the checks that an edit is held against: whoever makes it runs them with all their samples.
fn few(config: Config) -> Config {
    let tenth = |n: u32| n.div_ceil(10);
    Config { runs: tenth(config.runs), traces: tenth(config.traces), ..config }
}

impl Spent {
    fn of(runs: &Runs<'_>) -> Spent {
        Spent { checks: runs.cost, steps: runs.steps(), undecided: false }
    }

    fn add_to(self, cost: &mut Cost, dropped: bool) {
        cost.ran += self.checks.ran;
        cost.cached += self.checks.cached;
        cost.steps += self.steps;
        cost.dropped += u32::from(dropped && !self.undecided);
        cost.untried += u32::from(self.undecided);
    }
}
