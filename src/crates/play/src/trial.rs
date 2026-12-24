//! A program with one edit, held against the checks that could say something else with it. On a few of their samples:
//! somebody waits in a browser, and sees all of them run once the edit is made.

use crate::session::config;
use spec_lang_cache::{Key, Keys};
use spec_lang_ident::{Index, Moves};
use spec_lang_ir::Program;
use spec_lang_testing::{Allowance, Check, Config};

/// Evaluation steps for the checks with one edit. A check that comes to the end of them has not passed.
pub(crate) const STEPS: Allowance = Allowance { together: 5_000_000, each: 1_000_000 };
/// Traces and draws of a check.
const FEW: u32 = 20;

pub(crate) fn few() -> Config {
    Config { runs: FEW, traces: FEW, ..config() }
}

/// Each check with the key of all it could read.
pub(crate) fn keyed(p: &Program, checks: Vec<Check>) -> Vec<(Check, Key)> {
    let index = Index::of(p, &Moves::default());
    let config = few();
    let keys = Keys::of(p, &index, &config);
    checks.into_iter().map(|check| (check, keys.key(check))).collect()
}

/// Those of the checks that could say something else in a program with an edit: the others read what they did.
pub(crate) fn at_stake(before: &[(Check, Key)], edited: &Program) -> impl Iterator<Item = Check> {
    let now = keyed(edited, before.iter().map(|(check, _)| *check).collect());
    let differs = before.iter().zip(now).filter(|((_, before), (_, now))| before != now);
    differs.map(|(_, (check, _))| check)
}

#[cfg(test)]
mod tests {
    use super::*;
    use spec_lang_testing::checks;
    use spec_lang_types::Checked;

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
        let prog = program(TWO).prog;
        let before = keyed(&prog, checks(&prog));
        let touched = |from: &str, to: &str| {
            let edited = program(&TWO.replace(from, to)).prog;
            at_stake(&before, &edited).map(|check| check.name(&edited)).collect::<Vec<_>>()
        };
        assert_eq!(touched("n + 1", "n + 2"), ["two.steps", "two.all"]);
        assert_eq!(touched("n * 2", "n * 3"), ["two.doubles", "two.all"]);
        assert_eq!(touched("n + 1", "n + 1"), [""; 0]);
    }
}
