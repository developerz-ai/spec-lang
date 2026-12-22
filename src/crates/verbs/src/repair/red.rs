//! One red check: what it came to, which edits could change that, and whether one makes it pass.

use super::asked::could_change;
use super::spent::Spent;
use super::{Among, ONE};
use crate::Loaded;
use crate::test::{Trial, like};
use spec_lang_diag::contract::{Checked as Counted, Effect, Fix};
use spec_lang_diag::{Diag, Edit};
use spec_lang_ir::{DeclRef, RuleDecl};
use spec_lang_mutate::{Mutant, Op, repairs, wanted};
use spec_lang_testing::{Allowance, Came, Check, Found, Judged, Runner, Since, Status, checks, place};
use spec_lang_types::Checked;
use spec_lang_wire::Json;
use std::cmp::Reverse;

pub(super) struct Red<'a> {
    trial: &'a Trial<'a>,
    pub(super) check: Check,
    pub(super) name: String,
    /// What it comes to as the program is, up to the run that breaks it.
    came: Came,
    /// Whether that was more than it may take, so that more would have come.
    is_cut: bool,
    /// What broke it, of a check that draws its cases, as text: each edit is tried on a thread of its own.
    found: Option<Json>,
    /// What it took.
    pub(super) steps: u64,
    /// What it may take with one edit.
    one: Allowance,
}

impl<'a> Red<'a> {
    pub(super) fn of(trial: &'a Trial<'a>, check: Check) -> Self {
        let p = &trial.base.program.prog;
        let mut unchanged = Runner::tracing(&trial.base.program, trial.config, ONE);
        let Judged { found, came, .. } = unchanged.check(check);
        let found = found.and_then(|found| found.json(p));
        let (one, is_cut) = (like(unchanged.longest(), ONE), unchanged.ran_out());
        Red { trial, check, name: check.name(p), came, is_cut, found, steps: unchanged.steps(), one }
    }

    /// The edits that could change its run, those of the declaration it called last first.
    pub(super) fn edits(&self, among: Among<'_>) -> Vec<Mutant> {
        let p = &self.trial.base.program.prog;
        let is_among = |d: &DeclRef| match among {
            Among::All => true,
            Among::Changed(names) => names.contains(&p.qualified(p.info(*d))),
        };
        let reached = self.reached().into_iter().filter(is_among);
        let could_change = |m: &Mutant| self.is_cut || could_change(p, &self.came, m);
        reached.flat_map(|d| repairs(p, d)).filter(could_change).collect()
    }

    /// The program's own `fn`s and rules that the check calls, the one it called last first: what is wrong at the end
    /// of a run is seldom far from there.
    pub(super) fn reached(&self) -> Vec<DeclRef> {
        let p = &self.trial.base.program.prog;
        let last = |d: DeclRef| {
            let rule = if let DeclRef::Rule(r) = d { Some(p.rule(r)) } else { None };
            let clauses = rule.into_iter().flat_map(RuleDecl::clauses).map(|(_, g)| g.cond.span);
            let places = std::iter::once(p.info(d).name_span).chain(clauses);
            places.filter_map(|at| Some(self.came.choices.get(&place(at))?.last)).max()
        };
        let mut called: Vec<(Reverse<u64>, DeclRef)> = p.own().filter_map(|d| Some((Reverse(last(d)?), d))).collect();
        called.sort_by_key(|(last, _)| *last);
        called.into_iter().map(|(_, d)| d).collect()
    }

    /// Whether the check passes with the edit.
    pub(super) fn mends(&self, m: &Mutant) -> (bool, Spent) {
        let mut spent = Spent::load();
        let passes = self.trial.load(m).is_some_and(|mended| {
            let (passes, more) = self.passes(&mended);
            spent.add(&more);
            passes
        });
        (passes, spent)
    }

    /// Whether it passes in the program with an edit.
    pub(super) fn passes(&self, mended: &Loaded<Checked>) -> (bool, Spent) {
        let p = &mended.program.prog;
        let Some(check) = checks(p).into_iter().find(|c| c.name(p) == self.name) else { return Default::default() };
        // The case that broke it is one run of the hundreds that the check has.
        let mut case = Runner::allowed(&mended.program, self.trial.config, self.one);
        let found = self.found.as_ref().and_then(|found| Found::read(p, check, found));
        let is_broken = found.is_some_and(|found| case.again(check, found, Since::Nothing).is_some());
        let mut spent = Spent { steps: case.steps(), ..Spent::default() };
        if is_broken {
            return (false, spent);
        }
        let mut runs = self.trial.runs(mended, self.trial.config, self.one);
        let passes = runs.check(check).status == Status::Pass;
        spent.add(&Spent::of(&runs));
        (passes, spent)
    }

    /// Whether a law holds of the program with the edit because a rule that let somebody call it refuses everybody now.
    pub(super) fn does_less(&self, mended: &Loaded<Checked>) -> bool {
        let Check::Law(l) = self.check else { return false };
        // The edit is inside a body, so the tables are the same.
        let accepts =
            |loaded: &Loaded<Checked>| Runner::allowed(&loaded.program, self.trial.config, self.one).accepts(l);
        !accepts(self.trial.base).is_subset(&accepts(mended))
    }

    /// To ask for what the program gives turns a check green as well, and says that the program was right.
    pub(super) fn tempting(&self, d: &Diag) -> Option<Fix> {
        let p = &self.trial.base.program.prog;
        let wanted = wanted(p, self.check.decl(), d.span?)?;
        let m = Mutant { op: Op::Denial, decl: self.check.decl(), span: wanted, text: d.found.clone()? };
        self.mends(&m).0.then(|| Fix {
            does: format!("the example asks for `{}`", m.text),
            edits: vec![Edit { span: m.span, text: m.text.clone() }],
            effect: Effect::Weakens,
            checked: Counted { green: 1, ..Counted::default() },
        })
    }
}
