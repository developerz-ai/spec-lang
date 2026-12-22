//! Which checks somebody means: by a name, or by what is different since a commit.

use crate::{Loaded, Overlay, Project};
use spec_lang_ident::Hash;
use spec_lang_ir::{DeclRef, ModuleId, Program};
use spec_lang_testing::{Check, Config, checks, checks_of};
use spec_lang_types::Checked;
use std::collections::BTreeSet;

/// The checks `names` mean, in the order a report lists them. A name is a check (`todo.board.tag case[1]`), a module,
/// which is every check in it, or a declaration, which is every check that reaches it through what is named.
pub fn named(loaded: &Loaded<Checked>, names: &[impl AsRef<str>]) -> Result<Vec<Check>, String> {
    let all = checks(&loaded.program.prog);
    let each = names.iter().map(|name| one(loaded, &all, name.as_ref())).collect::<Result<Vec<_>, _>>()?;
    let chosen: BTreeSet<Check> = each.into_iter().flatten().collect();
    Ok(all.into_iter().filter(|c| chosen.contains(c)).collect())
}

fn one(loaded: &Loaded<Checked>, all: &[Check], name: &str) -> Result<Vec<Check>, String> {
    let p = &loaded.program.prog;
    if let Some((decl, _)) = name.split_once(' ') {
        let row = checks_of(p, declared(p, decl)?).into_iter().find(|c| c.name(p).ends_with(name));
        return row.map(|c| vec![c]).ok_or_else(|| format!("the program has no check `{name}`"));
    }
    let (of, chosen): (_, Vec<Check>) = match module(p, name) {
        Some(m) => ("module", all.iter().copied().filter(|c| p.info(c.decl()).module == m).collect()),
        None => {
            let d = declared(p, name)?;
            let reaches = |c: &Check| loaded.index().reached(&[c.decl()]).iter().any(|e| e.r == d);
            ("declaration", all.iter().copied().filter(reaches).collect())
        }
    };
    if chosen.is_empty() { Err(format!("no check reaches the {of} `{name}`")) } else { Ok(chosen) }
}

/// A module by its whole name, or by the end of it when no declaration ends so.
fn module(p: &Program, name: &str) -> Option<ModuleId> {
    let own = || (0..).map(ModuleId).zip(&p.modules).skip(1).filter(|(_, m)| m.library.is_none());
    let whole = own().find(|(_, m)| m.name == name);
    let end = || {
        let mut ends = own().filter(|(_, m)| m.name.ends_with(&format!(".{name}")));
        ends.next().filter(|_| ends.next().is_none() && p.find_decl(name) == Err(Vec::new()))
    };
    whole.or_else(end).map(|(id, _)| id)
}

fn declared(p: &Program, name: &str) -> Result<DeclRef, String> {
    p.find_decl(name).map_err(|candidates| match candidates.as_slice() {
        [] => format!("`{name}` names nothing in this program"),
        many => format!("`{name}` is not one name; candidates: {}", many.join(", ")),
    })
}

/// The checks that could read something which is not as it is in the commit `rev`: another could only say now what it
/// said then.
pub fn since(project: &Project, now: &Loaded<Checked>, rev: &str, config: &Config) -> Result<Vec<Check>, String> {
    let all = checks(&now.program.prog);
    let before = project.at(rev)?;
    // Of a program with errors no check says anything.
    let Some(Ok(before)) = before.map(|b| b.check(&Overlay::new())) else { return Ok(all) };
    let known: BTreeSet<Hash> = keys(&before, config).into_iter().map(|(_, key)| key).collect();
    Ok(keys(now, config).into_iter().filter(|(_, key)| !known.contains(key)).map(|(c, _)| c).collect())
}

/// Every check with the hash of all it could read.
pub(crate) fn keys(loaded: &Loaded<Checked>, config: &Config) -> Vec<(Check, Hash)> {
    let p = &loaded.program.prog;
    checks(p).into_iter().map(|c| (c, spec_lang_cache::key(p, loaded.index(), c, config))).collect()
}
