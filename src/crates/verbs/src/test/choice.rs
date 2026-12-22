//! Which checks somebody means: by a name, or by what is different since a commit.

use crate::called::{self, modules};
use crate::{Loaded, Overlay, Project};
use spec_lang_cache::Keys;
use spec_lang_ident::Hash;
use spec_lang_ir::DeclRef;
use spec_lang_testing::{Check, Config, checks, checks_of};
use spec_lang_types::Checked;
use std::collections::{BTreeMap, BTreeSet};

/// Every check, in the order a report lists them.
pub fn all(loaded: &Loaded<Checked>) -> Vec<Check> {
    checks(&loaded.program.prog)
}

/// The checks `names` mean, in the order a report lists them. A name is a check (`todo.board.tag case[1]`), a module
/// or a directory of modules, which is every check in it, or a declaration, which is every check that reaches it through what is named.
pub fn named(loaded: &Loaded<Checked>, names: &[impl AsRef<str>]) -> Result<Vec<Check>, String> {
    let all = all(loaded);
    let each = names.iter().map(|name| one(loaded, &all, name.as_ref())).collect::<Result<Vec<_>, _>>()?;
    let chosen: BTreeSet<Check> = each.into_iter().flatten().collect();
    Ok(all.into_iter().filter(|c| chosen.contains(c)).collect())
}

fn one(loaded: &Loaded<Checked>, all: &[Check], name: &str) -> Result<Vec<Check>, String> {
    let p = &loaded.program.prog;
    if let Some((decl, _)) = name.split_once(' ') {
        let row = checks_of(p, called::decl(p, decl)?).into_iter().find(|c| c.name(p).ends_with(name));
        return row.map(|c| vec![c]).ok_or_else(|| format!("the program has no check `{name}`"));
    }
    let modules = modules(p, name);
    if !modules.is_empty() {
        let within = all.iter().copied().filter(|c| modules.contains(&p.info(c.decl()).module)).collect();
        return some(within, || format!("`{name}` has no check"));
    }
    let d = called::decl(p, name)?;
    some(reaching(loaded, all, d), || format!("no check reaches `{name}`"))
}

/// The checks of `all` that reach a declaration through what is named.
pub(super) fn reaching(loaded: &Loaded<Checked>, all: &[Check], d: DeclRef) -> Vec<Check> {
    let reaches = |c: &Check| loaded.index().reached(&[c.decl()]).iter().any(|e| e.r == d);
    all.iter().copied().filter(reaches).collect()
}

/// Whoever names what no check is of is told so, not that all is well.
fn some(chosen: Vec<Check>, none: impl Fn() -> String) -> Result<Vec<Check>, String> {
    if chosen.is_empty() { Err(none()) } else { Ok(chosen) }
}

/// The declarations `names` mean, one or all of a module; without names, every one of the project.
pub fn declarations(loaded: &Loaded<Checked>, names: &[impl AsRef<str>]) -> Result<Vec<DeclRef>, String> {
    let p = &loaded.program.prog;
    let own = || p.own().filter(|d| p.module(p.info(*d).module).library.is_none());
    let mut chosen = BTreeSet::new();
    for name in names.iter().map(AsRef::as_ref) {
        let modules = modules(p, name);
        if modules.is_empty() {
            chosen.insert(called::decl(p, name)?);
        } else {
            chosen.extend(own().filter(|d| modules.contains(&p.info(*d).module)));
        }
    }
    Ok(own().filter(|d| names.is_empty() || chosen.contains(d)).collect())
}

/// The checks that could read something which is not as it is in the commit `rev`: another could only say now what it
/// said then.
pub fn since(project: &Project, now: &Loaded<Checked>, rev: &str, config: &Config) -> Result<Vec<Check>, String> {
    let all = all(now);
    let (before, commit) = project.at(rev)?;
    // Of a program with errors no check says anything, and every check reads the libraries.
    let Ok(before) = before.check(&Overlay::new()) else { return Ok(all) };
    if project.libraries_differ(&now.program.prog, &commit) {
        return Ok(all);
    }
    let known: BTreeSet<Hash> = keys(&before, config).into_values().collect();
    let keys = keys(now, config);
    Ok(all.into_iter().filter(|c| keys.get(c).is_none_or(|key| !known.contains(key))).collect())
}

/// Every check with the hash of all it could read.
pub(crate) fn keys(loaded: &Loaded<Checked>, config: &Config) -> BTreeMap<Check, Hash> {
    let p = &loaded.program.prog;
    let keys = Keys::of(p, loaded.index(), config);
    checks(p).into_iter().map(|c| (c, keys.key(c))).collect()
}
