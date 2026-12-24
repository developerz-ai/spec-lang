//! What would make a red check green: small edits of what its run called, each tried. An edit is offered when the
//! program checks with it, the check passes on all its samples, and no check that was green fails.
//!
//! The edits are those of [`spec_lang_mutate::repairs`], as for `spec-lang test`. That one searches with more threads
//! and more patience; here somebody waits in a browser, and a worker does one thing at a time.

use crate::session::{Session, Source, config, edited};
use crate::shape::{arr, place};
use spec_lang_cache::{Key, Keys};
use spec_lang_ident::{Index, Moves};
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
    let red = Red { check, judged, accepted: accepted(&session.program, check), green: green(&session.program) };
    let edits = red.judged.came.reached(p).into_iter().flat_map(|d: DeclRef| repairs(p, d)).take(EDITS);
    let found: Vec<Mutant> = edits.filter(|m| red.is_mended(p, sources, m)).take(MENDS).collect();
    arr(&found, |m| {
        let edit = Object::new().set("place", place(&p.sources, m.span)).set("text", &m.text);
        Object::new().set("does", m.does(p)).set("edits", vec![edit])
    })
}

/// A red check, what it came to, the rules its trace called without a refusal, and the green checks. The numbers of
/// declarations and checks are the same in a program with an edit: it is inside one declaration.
struct Red {
    check: Check,
    judged: Judged,
    accepted: BTreeSet<RuleId>,
    green: Vec<(Check, Key)>,
}

impl Red {
    fn is_mended(&self, p: &Program, sources: &[Source], m: &Mutant) -> bool {
        edited(p, sources, m.span, &m.text).is_some_and(|mended| {
            self.passes(p, &mended) && {
                let mut runner = Runner::allowed(&mended, few(), STEPS);
                at_stake(&self.green, &mended.prog).all(|check| runner.check(check).check.status == Status::Pass)
            }
        })
    }

    /// The case that broke it is asked before the hundreds of others. A law that holds because a rule which let
    /// somebody call it refuses everybody now is not mended.
    fn passes(&self, p: &Program, mended: &Checked) -> bool {
        let check = self.check;
        let mut runner = Runner::allowed(mended, config(), STEPS);
        let found = self.judged.found.as_ref().and_then(|found| Found::read(&mended.prog, check, &found.json(p)?));
        let is_broken = found.is_some_and(|found| runner.again(check, found, Since::Nothing).is_some());
        !is_broken
            && runner.check(check).check.status == Status::Pass
            && self.accepted.is_subset(&accepted(mended, check))
    }
}

/// The rules that the traces of a law call and that do not refuse every call.
fn accepted(program: &Checked, check: Check) -> BTreeSet<RuleId> {
    let Check::Law(law) = check else { return BTreeSet::new() };
    Runner::allowed(program, config(), STEPS).accepts(law)
}

/// The checks that pass on a few of their samples, each with the key of all it could read.
fn green(program: &Checked) -> Vec<(Check, Key)> {
    let mut runner = Runner::allowed(program, few(), STEPS);
    let p = &program.prog;
    let passing: Vec<Check> =
        checks(p).into_iter().filter(|check| runner.check(*check).check.status == Status::Pass).collect();
    keyed(p, passing)
}

/// Those of the green checks that could say something else in a program with an edit: the others read what they did.
fn at_stake(green: &[(Check, Key)], mended: &Program) -> impl Iterator<Item = Check> {
    let now = keyed(mended, green.iter().map(|(check, _)| *check).collect());
    let differs = green.iter().zip(now).filter(|((_, before), (_, now))| before != now);
    differs.map(|(_, (check, _))| check)
}

fn keyed(p: &Program, checks: Vec<Check>) -> Vec<(Check, Key)> {
    let index = Index::of(p, &Moves::default());
    let config = few();
    let keys = Keys::of(p, &index, &config);
    checks.into_iter().map(|check| (check, keys.key(check))).collect()
}

fn few() -> Config {
    Config { runs: FEW, traces: FEW, ..config() }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TWO: &str = "\
fn next(n: Int) -> Int = n + 1;
fn twice(n: Int) -> Int = n * 2;
fn after(n: Int) -> Int = next(n);
test steps = { assert after(1) == 2; }
test doubles = { assert twice(2) == 4; }
test all(n: 0..=9) = { assert twice(n) < after(2 * n); }
";

    fn program(text: &str) -> Checked {
        let prog = crate::session::load(&[("two.slg".to_string(), text.to_string())]).unwrap();
        spec_lang_check::check(prog).unwrap()
    }

    #[test]
    fn an_edit_is_held_against_the_checks_that_read_it() {
        let green = green(&program(TWO));
        let touched = |from: &str, to: &str| {
            let mended = program(&TWO.replace(from, to)).prog;
            at_stake(&green, &mended).map(|check| check.name(&mended)).collect::<Vec<_>>()
        };
        assert_eq!(touched("n + 1", "n + 2"), ["two.steps", "two.all"]);
        assert_eq!(touched("n * 2", "n * 3"), ["two.doubles", "two.all"]);
        assert_eq!(touched("n + 1", "n + 1"), [""; 0]);
    }
}
