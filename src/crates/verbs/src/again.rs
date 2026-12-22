//! The same error again: what helps somebody whose last edits all ended with it (docs/idea/07-agent-loop.md, "The same
//! error again"). Nothing here asks for less than the check does.

use crate::repair::localised;
use crate::{Loaded, Project};
use spec_lang_cache::{Runs, Store};
use spec_lang_diag::Diag;
use spec_lang_ir::Program;
use spec_lang_testing::{CheckResult, Config, checks, steps};
use spec_lang_types::Checked;

/// What stays of an error when its values are others: its code, declaration and place, and the rules its
/// counterexample calls. Another counterexample is progress, and another error.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Fingerprint {
    code: &'static str,
    decl: Option<String>,
    at: Option<String>,
    calls: Vec<String>,
}

impl Fingerprint {
    pub(crate) fn of(d: &Diag) -> Fingerprint {
        let calls = d.counterexample.iter().flat_map(|c| &c.trace);
        let calls = calls.map(|call| call.split('(').next().unwrap_or_default().to_string()).collect();
        Fingerprint { code: d.code, decl: d.decl.clone(), at: d.at.clone(), calls }
    }
}

/// Say more of a red check, whose error so many edits in a row have ended with: from the second on the declaration
/// with the first fix made, from the third on the run that fails and where its wrong value is made, from the fourth on
/// that it is time to ask.
pub(crate) fn help(
    project: &Project,
    loaded: &Loaded<Checked>,
    red: &mut CheckResult,
    times: u32,
    config: Config,
    store: &Store,
) {
    let p = &loaded.program.prog;
    let known = red.clone();
    let Some(d) = &mut red.diag else { return };
    if times >= 2 {
        d.whole = whole(p, d);
    }
    if times >= 3 {
        let check = checks(p).into_iter().find(|c| c.name(p) == known.name);
        d.steps = check.and_then(|check| {
            let case = Runs::new(&loaded.program, loaded.index(), config, store).case(check);
            steps(&loaded.program, config, check, case.as_ref())
        });
        if d.fixes.is_empty() {
            d.notes.extend(localised(project, loaded, &known, config, store));
        }
    }
    if times >= 4 {
        let handle = d.counterexample.as_ref().and_then(|c| c.replay.as_deref());
        let shows = handle.map(|h| format!(": `spec-lang test --replay {h}` shows them this run")).unwrap_or_default();
        d.notes.push(format!("stop here and ask whoever says what `{}` is to hold{shows}", known.decl));
    }
}

/// The declaration that the first fix changes, as it is with it.
fn whole(p: &Program, d: &Diag) -> Option<String> {
    let [edit] = &d.fixes.first()?.edits[..] else { return None };
    let holds = |s: spec_lang_syntax::Span| s.file == edit.span.file && s.lo <= edit.span.lo && edit.span.hi <= s.hi;
    let at = p.own().map(|d| p.info(d).span).find(|s| holds(*s))?;
    let (text, from) = (p.snippet(at), |place: u32| (place - at.lo) as usize);
    Some(format!("{}{}{}", text.get(..from(edit.span.lo))?, edit.text, text.get(from(edit.span.hi)..)?))
}
