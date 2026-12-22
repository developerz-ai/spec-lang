//! `E-VACUOUS`: a check that passed and asked nothing.

use crate::Loaded;
use spec_lang_cache::Tested;
use spec_lang_diag::Diag;
use spec_lang_testing::{Check, checks};
use spec_lang_types::Checked;
use std::collections::BTreeMap;

/// The premises of the checks of `tested` that no run met: what stands right of them was never asked.
pub fn vacuous(loaded: &Loaded<Checked>, tested: &Tested) -> Vec<Diag> {
    let p = &loaded.program.prog;
    let all: BTreeMap<String, Check> = checks(p).into_iter().map(|c| (c.name(p), c)).collect();
    let mut found = Vec::new();
    for result in tested.report.checks.iter().filter(|c| !c.unmet.is_empty()) {
        let Some(check) = all.get(&result.name) else { continue };
        for at in result.unmet_at(p, *check) {
            let message = format!("nothing met this premise in {}", result.evidence);
            found.push(
                Diag::warning("E-VACUOUS", at, message)
                    .with_decl(&result.decl)
                    .with_note("what stands right of `implies` was never asked, so the check holds whatever it says")
                    .with_note("draw what meets it, narrow the parameter's type to it, or give an example that does"),
            );
        }
    }
    found
}
