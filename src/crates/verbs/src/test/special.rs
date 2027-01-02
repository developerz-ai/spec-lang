//! `E-SPECIAL`: a branch that nothing but an example needs.

use super::choice::{all, reaching};
use super::trial::{ALLOWED, Trial, is_red};
use crate::{Loaded, Project};
use spec_lang_cache::{Runs, Store, Tested};
use spec_lang_diag::Diag;
use spec_lang_ir::Program;
use spec_lang_mutate::{Special, literals, specials};
use spec_lang_testing::{Allowance, Check, Config, Status};
use spec_lang_types::Checked;
use spec_lang_wire::Json;
use std::collections::{BTreeMap, BTreeSet};

/// The branches on one certain value without which only the checks that name the value turn red, among those that passed.
/// Nothing is said of a branch that a check reaches which is not in `tested`: that one could be what needs it.
pub fn special(
    project: &Project,
    loaded: &Loaded<Checked>,
    tested: &Tested,
    config: Config,
    store: &Store,
) -> Vec<Diag> {
    let p = &loaded.program.prog;
    let said: BTreeMap<&str, Status> = tested.report.checks.iter().map(|c| (c.name.as_str(), c.status)).collect();
    let all = all(loaded);
    // What the index knows already needs no program loaded; `judge` asks the rest.
    let left_out: Vec<Check> = all.iter().copied().filter(|c| !said.contains_key(&*c.name(p))).collect();
    let is_asked = |s: &Special| left_out.is_empty() || reaching(loaded, &left_out, s.without.decl).is_empty();
    let found: Vec<Special> = specials(p).into_iter().filter(is_asked).collect();
    if found.is_empty() {
        return Vec::new();
    }
    // What the trials say hangs on the program, its declarations in their order, on the settings that sample, and on what
    // the run said.
    let index = loaded.index();
    let written = index.program().hash;
    let settings = format!("{:?}", Config { jobs: 1, digests: false, ..config });
    let mut from = vec![b"special".as_slice(), settings.as_bytes(), &written.0];
    from.extend(index.decls.iter().map(|d| d.id.as_bytes()));
    from.push(b"");
    from.extend(said.iter().flat_map(|(name, status)| [name.as_bytes(), status.as_str().as_bytes()]));
    let reds = store.kept(&from, || {
        let trial = Trial::of(project, loaded, config, store);
        let says: Vec<(Check, BTreeSet<String>)> = all.iter().map(|c| (*c, literals(&text_of(p, *c)))).collect();
        let naming = |s: &Special| says.iter().filter(|(_, says)| says.contains(&s.literal)).map(|(c, _)| *c).collect();
        found.iter().map(|s| judge(&trial, s, &naming(s), &said)).collect()
    });
    let reds = reds.as_arr().unwrap_or_default().iter().map(|red| red.as_arr().unwrap_or_default());
    found.iter().zip(reds).filter_map(|(s, red)| warning(p, s, red)).collect()
}

/// The checks that turn red without the branch, when each of them names its literal: those are `naming`. They come first:
/// where the branch goes and none of them says so, there is nothing to warn of, whatever the others say, and the others
/// are the laws, which take the time.
fn judge(
    trial: &Trial<'_>,
    s: &Special,
    naming: &BTreeSet<Check>,
    said: &BTreeMap<&str, Status>,
) -> Option<Vec<String>> {
    if naming.is_empty() {
        return None;
    }
    let without = trial.load(&s.without)?;
    let q = &without.program.prog;
    let mut runs = trial.runs(&without, trial.config, ALLOWED);
    let (first, rest): (Vec<Check>, Vec<Check>) = trial.touched(&without).into_iter().partition(|c| naming.contains(c));
    let mut red = Vec::new();
    for check in first {
        if is_red_without(&mut runs, check, q, said)? {
            red.push(check.name(q));
        }
    }
    if red.is_empty() {
        return None;
    }
    // What is left of the steps, on every thread. The steps of a red check hang on the threads, and here one ends it all.
    let left = Allowance { together: ALLOWED.together.saturating_sub(runs.steps()), ..ALLOWED };
    let mut runs = trial.runs(&without, Config { jobs: trial.jobs, ..trial.config }, left);
    for check in rest {
        if is_red_without(&mut runs, check, q, said)? {
            return None;
        }
    }
    Some(red)
}

/// Whether a check that passed with the branch is red without it. `None` where that is not known: this run was not asked
/// for the check, or it came to the end of its steps.
fn is_red_without(runs: &mut Runs<'_>, check: Check, q: &Program, said: &BTreeMap<&str, Status>) -> Option<bool> {
    if *said.get(&*check.name(q))? != Status::Pass {
        return Some(false);
    }
    let red = is_red(&runs.check(check));
    (!runs.ran_out()).then_some(red)
}

fn warning(p: &Program, s: &Special, red: &[Json]) -> Option<Diag> {
    let because = red.first()?.as_str()?;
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

/// What a check says itself: a row of a table by its own text.
fn text_of(p: &Program, check: Check) -> String {
    match check {
        Check::Row(..) => check.label(p),
        Check::Test(_) | Check::Property(_) | Check::Law(_) => p.snippet(p.info(check.decl()).span).to_string(),
    }
}
