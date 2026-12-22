//! `E-SPECIAL`: a branch that nothing but an example needs.

use super::trial::{ALLOWED, Trial, is_red};
use crate::{Loaded, Project};
use spec_lang_cache::{Store, Tested};
use spec_lang_diag::Diag;
use spec_lang_ir::Program;
use spec_lang_mutate::{Special, literals, specials};
use spec_lang_testing::{Check, Config, Status};
use spec_lang_types::Checked;
use std::collections::BTreeSet;

/// The branches on one certain value without which only the checks that name the value turn red. They are looked for
/// among the checks of `tested` that passed.
pub fn special(
    project: &Project,
    loaded: &Loaded<Checked>,
    tested: &Tested,
    config: Config,
    store: &Store,
) -> Vec<Diag> {
    let p = &loaded.program.prog;
    let found: Vec<Special> = p.own().flat_map(|d| specials(p, d)).collect();
    if found.is_empty() {
        return Vec::new();
    }
    let passed = tested.report.checks.iter().filter(|c| c.status == Status::Pass);
    let passed: BTreeSet<&str> = passed.map(|c| c.name.as_str()).collect();
    let trial = Trial::of(project, loaded, config, store);
    found.iter().filter_map(|s| judge(&trial, s, &passed)).collect()
}

fn judge(trial: &Trial<'_>, s: &Special, passed: &BTreeSet<&str>) -> Option<Diag> {
    let without = trial.load(&s.without)?;
    let q = &without.program.prog;
    let mut runs = trial.runs(&without, trial.config, ALLOWED);
    let mut red = Vec::new();
    for check in trial.touched(&without).into_iter().filter(|c| passed.contains(c.name(q).as_str())) {
        let red_without = is_red(&runs.check(check));
        if runs.ran_out() {
            return None;
        }
        if red_without {
            if !names(q, check, &s.literal) {
                return None;
            }
            red.push(check.name(q));
        }
    }
    let p = &trial.base.program.prog;
    let because = red.first()?;
    let more = red.len() - 1;
    let because = if more == 0 { format!("`{because}`") } else { format!("`{because}` and {more} more") };
    let message = format!("{} is special here and named nowhere but in an example", s.literal);
    let d = Diag::warning("E-SPECIAL", s.without.span, message).with_decl(p.qualified(p.info(s.without.decl)));
    Some(
        d.with_note(format!("without this branch only {because} fails, which gives that value")).with_note(
            "if the value matters, a constant, a type or a law says so; if not, the body is written to pass",
        ),
    )
}

/// Whether a check says the literal itself: a row of a table by its own text.
fn names(p: &Program, check: Check, literal: &str) -> bool {
    let text = match check {
        Check::Row(..) => check.label(p),
        Check::Test(_) | Check::Property(_) | Check::Law(_) => p.snippet(p.info(check.decl()).span).to_string(),
    };
    literals(&text).contains(literal)
}
