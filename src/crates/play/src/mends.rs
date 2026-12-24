//! What would make a red check green: small edits of what its run called, each tried. An edit is offered when the
//! program checks with it, the check passes on all its samples, and no check that was green fails.
//!
//! The edits are those of [`spec_lang_mutate::repairs`], as for `spec-lang test`. That one searches with more threads
//! and more patience; here somebody waits in a browser, and a worker does one thing at a time.

use crate::session::{Session, Source, config, edited};
use crate::shape::{arr, place};
use spec_lang_ir::{DeclRef, Program, RuleId};
use spec_lang_mutate::{Mutant, repairs};
use spec_lang_testing::{Allowance, Check, Config, Found, Judged, Runner, Since, Status, checks};
use spec_lang_types::Checked;
use spec_lang_wire::{Json, Object};
use std::collections::BTreeSet;

/// So many mends are found at the most, and so many edits tried.
const MENDS: usize = 3;
const EDITS: usize = 60;
/// Evaluation steps for the checks with one edit. A check that comes to the end of them has not passed.
const STEPS: Allowance = Allowance { together: 5_000_000, each: 1_000_000 };
/// Traces and draws of the checks that were green: whoever takes the edit sees them run with all of theirs.
const FEW: u32 = 20;

/// `[{does, edits: [{place, text}]}]` for the first red check of a unit; none when it is green or nothing small mends it.
pub fn mends(sources: &[Source], session: &Session, unit: usize) -> Json {
    let Some(&decl) = session.plan.get(unit) else { return Json::Arr(Vec::new()) };
    let p = &session.program.prog;
    let mut runner = Runner::tracing(&session.program, config(), STEPS);
    let red = checks(p).into_iter().filter(|c| c.decl() == decl).find_map(|check| {
        let judged = runner.check(check);
        (judged.check.status == Status::Fail).then_some((check, judged))
    });
    let Some((check, judged)) = red else { return Json::Arr(Vec::new()) };
    let red = Red {
        name: check.name(p),
        judged,
        accepted: accepted(&session.program, check),
        green: green(&session.program),
    };
    let edits = red.judged.came.reached(p).into_iter().flat_map(|d: DeclRef| repairs(p, d)).take(EDITS);
    let found: Vec<Mutant> = edits.filter(|m| red.is_mended(p, sources, m)).take(MENDS).collect();
    arr(&found, |m| {
        let edit = Object::new().set("place", place(&p.sources, m.span)).set("text", &m.text);
        Object::new().set("does", m.does(p)).set("edits", vec![edit])
    })
}

/// A red check, what it came to, the rules its trace called without a refusal, and the names of the green checks.
struct Red {
    name: String,
    judged: Judged,
    accepted: BTreeSet<RuleId>,
    green: Vec<String>,
}

impl Red {
    fn is_mended(&self, p: &Program, sources: &[Source], m: &Mutant) -> bool {
        edited(p, sources, m.span, &m.text).is_some_and(|mended| {
            self.passes(p, &mended) && {
                let green = green(&mended);
                self.green.iter().all(|name| green.contains(name))
            }
        })
    }

    /// The case that broke it is asked before the hundreds of others. A law that holds because a rule which let
    /// somebody call it refuses everybody now is not mended.
    fn passes(&self, p: &Program, mended: &Checked) -> bool {
        let q = &mended.prog;
        let Some(check) = checks(q).into_iter().find(|c| c.name(q) == self.name) else { return false };
        let mut runner = Runner::allowed(mended, config(), STEPS);
        let found = self.judged.found.as_ref().and_then(|found| Found::read(q, check, &found.json(p)?));
        let is_broken = found.is_some_and(|found| runner.again(check, found, Since::Nothing).is_some());
        !is_broken
            && runner.check(check).check.status == Status::Pass
            && self.accepted.is_subset(&accepted(mended, check))
    }
}

/// The rules that the traces of a law call and that do not refuse every call. The numbers of the declarations are the
/// same in a program with an edit: it is inside one of them.
fn accepted(program: &Checked, check: Check) -> BTreeSet<RuleId> {
    let Check::Law(law) = check else { return BTreeSet::new() };
    Runner::allowed(program, config(), STEPS).accepts(law)
}

/// The checks that pass, on a few of their samples.
fn green(program: &Checked) -> Vec<String> {
    let few = Config { runs: FEW, traces: FEW, ..config() };
    let mut runner = Runner::allowed(program, few, STEPS);
    let p = &program.prog;
    let passing = checks(p).into_iter().filter(|c| runner.check(*c).check.status == Status::Pass);
    passing.map(|c| c.name(p)).collect()
}
