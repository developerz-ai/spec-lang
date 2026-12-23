//! What a name somebody types means in a program, and what to say when it means nothing.

use spec_lang_ir::{DeclRef, ModuleId, Program, nearest};
use std::collections::{BTreeMap, BTreeSet};

/// The declaration of a name, by its whole name or the end of it.
pub(crate) fn decl(p: &Program, name: &str) -> Result<DeclRef, String> {
    p.find_decl(name).map_err(|candidates| match candidates.as_slice() {
        [] => {
            let meant = near(p, name).map(|near| format!(": did you mean `{near}`?"));
            format!("`{name}` names nothing in this program{}", meant.unwrap_or_default())
        }
        many => format!("`{name}` is not one name; candidates: {}", many.join(", ")),
    })
}

/// The module of a name and those below it; else the one that ends so, when no declaration does.
pub(crate) fn modules(p: &Program, name: &str) -> BTreeSet<ModuleId> {
    let ids = |of: &dyn Fn(&str) -> bool| own(p).filter(|(_, m)| of(m)).map(|(id, _)| id).collect::<BTreeSet<_>>();
    let below = ids(&|m| m == name || m.starts_with(&format!("{name}.")));
    if !below.is_empty() || p.find_decl(name) != Err(Vec::new()) {
        return below;
    }
    let ends = ids(&|m| m.ends_with(&format!(".{name}")));
    if ends.len() == 1 { ends } else { BTreeSet::new() }
}

/// The modules of the project, without those of its libraries.
fn own(p: &Program) -> impl Iterator<Item = (ModuleId, &str)> {
    let all = (0..).map(ModuleId).zip(&p.modules).skip(1);
    all.filter(|(_, m)| m.library.is_none()).map(|(id, m)| (id, m.name.as_str()))
}

/// The whole name of what is spelt almost so, or of the one thing that begins so: as many words of it, from its end, as
/// `name` has.
fn near(p: &Program, name: &str) -> Option<String> {
    let words = name.split('.').count();
    let decls = p.own().map(|d| p.qualified(p.info(d)));
    let whole = decls.chain(own(p).map(|(_, m)| m.to_string()));
    let ends: BTreeMap<String, String> = whole
        .map(|whole| {
            let parts: Vec<&str> = whole.split('.').collect();
            (parts[parts.len().saturating_sub(words)..].join("."), whole)
        })
        .collect();
    let mut begun = ends.keys().filter(|end| end.starts_with(name));
    let only = begun.next().filter(|_| begun.next().is_none()).cloned();
    ends.get(&nearest(name, ends.keys()).or(only)?).cloned()
}
