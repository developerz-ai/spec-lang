//! Where a wrong value is made, when no edit of a known kind mends a check.

use super::red::Red;
use super::{LOT, WORK_OF_AN_EDIT};
use crate::test::Trial;
use crate::{Loaded, Project};
use spec_lang_cache::Store;
use spec_lang_mutate::{Mutant, constants};
use spec_lang_testing::{CheckResult, Config, checks};
use spec_lang_types::Checked;

/// Constants that are tried in the place of the expressions of what one red check reaches.
const CONSTANTS: usize = 256;

/// The smallest expression for which some constant makes a red check green: the wrong value is made there, or is what
/// it is made of. It says where to look, not what to write.
pub(crate) fn localised(
    project: &Project,
    loaded: &Loaded<Checked>,
    red: &CheckResult,
    config: Config,
    store: &Store,
) -> Option<String> {
    let p = &loaded.program.prog;
    let check = checks(p).into_iter().find(|c| c.name(p) == red.name)?;
    let trial = Trial::of(project, loaded, config, store);
    let d = red.diag.as_ref()?;
    // What the check wants is in its text, or in what it says.
    let wanted =
        format!("{} {} {}", red.label, p.snippet(p.info(check.decl()).span), d.expected.as_deref().unwrap_or_default());
    let red = Red::of(&trial, check);
    let mut tried: Vec<Mutant> = red.reached().into_iter().flat_map(|d| constants(p, d, &wanted)).collect();
    tried.sort_by_key(|m| m.span.hi - m.span.lo);
    tried.truncate(CONSTANTS);
    let mut work = 0;
    for lot in tried.chunks(LOT) {
        if work >= WORK_OF_AN_EDIT {
            break;
        }
        let ran = Trial::each(lot, config.jobs, |m| red.mends(m));
        work += ran.iter().map(|(_, spent)| spent.work(&trial)).sum::<u64>();
        if let Some((m, _)) = lot.iter().zip(&ran).find(|(_, (mends, _))| *mends) {
            let (was, at) = (m.was(p), p.location(m.span));
            return Some(format!(
                "with `{}` for `{was}` at {at} this check passes: what is wrong is made there",
                m.text
            ));
        }
    }
    None
}
