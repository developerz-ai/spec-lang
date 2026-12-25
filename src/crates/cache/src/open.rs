//! What broke a check, tried again before anything new is drawn: whether a fix holds is then known in one run, and what
//! was found once is not lost to another seed.

use crate::{Cache, Shelf};
use spec_lang_ident::Hash;
use spec_lang_ir::Program;
use spec_lang_testing::{Check, CheckResult, Config, Found, Judged, Runner, Says, Seen, Since};
use spec_lang_wire::{Json, Object, sha256};

/// The newest counterexamples of a check are kept, and tried in that order.
const KEPT: usize = 4;

/// How a counterexample was found that is not of this run.
const EARLIER: &str = "kept from an earlier run: ";

/// The kept counterexamples of the check of a name. Whatever program each is from, it counts only if it breaks the check
/// of this one.
pub(crate) struct Open<'p> {
    program: &'p Program,
    check: Check,
    at: Hash,
    /// Newest first: `{key, seen, found}`.
    entries: Vec<Json>,
}

impl<'p> Open<'p> {
    pub(crate) fn of(cache: &Cache, program: &'p Program, check: Check) -> Self {
        let at = Hash(sha256(&[b"open", check.kind().as_str().as_bytes(), check.name(program).as_bytes()]));
        let read = |entry: Json| Some(entry.as_arr()?.to_vec());
        let entries = cache.get(Shelf::Open, &at).and_then(read).unwrap_or_default();
        Open { program, check, at, entries }
    }

    pub(crate) fn none(program: &'p Program, check: Check) -> Self {
        Open { program, check, at: Hash([0; 32]), entries: Vec::new() }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Another one for other cases.
    pub(crate) fn stamp(&self) -> String {
        let each = self.entries.iter().filter_map(|e| Some(e.get("found")?.to_string()));
        each.map(|found| Hash(sha256(&[found.as_bytes()])).to_string()).collect::<Vec<_>>().join(" ")
    }

    /// The report of the run that broke the check when all it reads was as it is now.
    pub(crate) fn shown_as_it_was(
        &self,
        key: &Hash,
        runner: &mut Runner<'_>,
        config: &Config,
    ) -> Option<(CheckResult, Found)> {
        let entry = self.entries.iter().find(|e| is_of(e, key))?;
        let judged = runner.again(self.check, self.found(entry)?, Since::Nothing)?;
        let evidence = Seen::read(entry.get("seen")?)?.evidence(self.program, self.check, config);
        let found = judged.found?;
        let earlier = found.how.starts_with(EARLIER);
        Some((CheckResult { evidence, earlier, ..judged.check }, found))
    }

    /// The first that breaks the check still. `says` hears of it where making it smaller takes long.
    pub(crate) fn still_broken(&self, runner: &mut Runner<'_>, says: Says<'_>) -> Option<Judged> {
        self.entries.iter().find_map(|e| {
            let found = self.found(e)?;
            let how = format!("{EARLIER}{}", found.how.trim_start_matches(EARLIER));
            let judged = runner.again_heard(self.check, Found { how, ..found }, Since::Edits, says)?;
            Some(Judged { check: CheckResult { earlier: true, ..judged.check }, ..judged })
        })
    }

    fn found(&self, entry: &Json) -> Option<Found> {
        Found::read(self.program, self.check, entry.get("found")?)
    }

    pub(crate) fn keep(self, cache: &Cache, key: &Hash, result: &CheckResult, found: &Found) {
        if !found.is_said(self.program, self.check) {
            return;
        }
        let Some(json) = found.json(self.program) else { return };
        let entry = Object::new().set("key", key.to_string()).set("seen", Seen::of(result).json()).set("found", json);
        let others = self.entries.into_iter().filter(|e| !is_of(e, key));
        let entries: Vec<Json> = std::iter::once(entry.into()).chain(others).take(KEPT).collect();
        cache.put(Shelf::Open, &self.at, entries);
    }
}

fn is_of(entry: &Json, key: &Hash) -> bool {
    entry.get("key").and_then(Json::as_str) == Some(key.to_string().as_str())
}
