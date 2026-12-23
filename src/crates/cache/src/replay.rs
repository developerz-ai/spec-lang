//! A counterexample by its handle: kept when somebody is shown it, and run again when they ask for it.

use crate::{Cache, Shelf, Store};
use spec_lang_diag::Diag;
use spec_lang_diag::contract::Replay;
use spec_lang_ident::{Hash, Prefix, Space};
use spec_lang_ir::Program;
use spec_lang_testing::{Check, Config, Found, Runner, Since, checks};
use spec_lang_types::Checked;
use spec_lang_wire::{Json, Object, sha256};
use spec_lang_world::stack::with_stack;

/// Keep what broke `check`, and give its handle: the same for the same case, whichever run found it. One that nobody is
/// shown whole is not kept.
pub(crate) fn keep(cache: &Cache, p: &Program, check: Check, found: &Found) -> Option<Replay> {
    if !found.is_said(p, check) {
        return Some(Replay::Hidden);
    }
    let of = Object::new().set("kind", check.kind().as_str()).set("check", check.name(p));
    let case = Found { how: String::new(), from: 0, ..found.clone() };
    let hash = Hash(sha256(&[Json::from(of.clone().set("found", case.json(p)?)).to_string().as_bytes()]));
    cache.put(Shelf::Replays, &hash, of.set("found", found.json(p)?));
    Some(Replay::By(Space::Replay.of(hash).to_string()))
}

/// `d` with how to run its case again.
pub(crate) fn name(d: &mut Diag, replay: Replay) {
    match (&mut d.counterexample, replay) {
        (Some(c), replay) => c.replay = replay,
        (None, Replay::By(handle)) => d.notes.push(format!("again: spec-lang test --replay {handle}")),
        (None, Replay::Hidden) => {
            d.notes.push("no --replay: it has a value that is not shown, so it is not kept".into());
        }
        (None, Replay::Unasked) => {}
    }
}

/// A stored case, on the program as it is.
#[derive(Debug)]
pub struct Replayed {
    /// The name of the check it broke.
    pub check: String,
    /// What the check says of it, when it breaks it still.
    pub broken: Option<Diag>,
}

/// Run the case that `handle` names, and nothing else. The error says why there is none to run.
pub fn replay(program: &Checked, config: Config, store: &Store, handle: &str) -> Result<Replayed, String> {
    let cache = match store {
        Store::On(cache) | Store::Trials(cache) => cache,
        Store::Off => return Err("a counterexample is kept in the cache, and this run has none".into()),
        Store::Homeless(why) => return Err(format!("a counterexample is kept in the cache, and there is none: {why}")),
    };
    let prefix: Prefix = handle.parse().map_err(|e| format!("{e}"))?;
    if prefix.space != Space::Replay {
        return Err(format!("`{handle}` is no counterexample: the handle of one starts with `c:`"));
    }
    let entry = cache.find(Shelf::Replays, &prefix).map_err(|e| e.to_string())?;
    let said = |key: &str| entry.get(key).and_then(Json::as_str).unwrap_or_default();
    let (name, p) = (said("check"), &program.prog);
    let mut all = checks(p).into_iter();
    let check = all.find(|c| c.name(p) == name && c.kind().as_str() == said("kind"));
    let check = check.ok_or_else(|| format!("`{handle}` broke `{name}`, which this program does not have"))?;
    let broken = with_stack(|| {
        let found = Found::read(p, check, entry.get("found")?)?;
        Some(Runner::new(program, config).again(check, found, Since::Nothing).and_then(|judged| judged.check.diag))
    });
    let broken = broken.ok_or_else(|| format!("`{handle}` calls or gives what this program does not have any more"))?;
    Ok(Replayed { check: name.to_string(), broken })
}
