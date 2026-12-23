//! Which modules' words a module may write, read off the text of its `use` items: nothing is declared yet. That an item
//! names nothing is said when it is resolved.

use crate::ids::ModuleId;
use crate::lower::{Role, Tree};
use crate::program::Module;
use std::collections::{BTreeMap, BTreeSet};

/// Per module, each module it uses, and the one word it takes of it when it says so: `use errors.error;`.
pub(super) struct Reach<'t> {
    uses: BTreeMap<ModuleId, Vec<(ModuleId, Option<&'t str>)>>,
    /// The words of others that a vocabulary offers, and whose they are.
    offers: BTreeMap<(ModuleId, &'t str), ModuleId>,
}

impl<'t> Reach<'t> {
    pub(super) fn of(trees: &'t [Tree], modules: &[Module]) -> Self {
        let named = |name: &str| modules.iter().find(|m| m.name == name).map(|m| m.id);
        let mut out = Reach { uses: BTreeMap::new(), offers: BTreeMap::new() };
        for tree in trees {
            for u in &tree.file.uses {
                let whole = named(&u.path.dotted()).map(|m| (m, None));
                let part = || {
                    let (last, init) = u.path.segments.split_last()?;
                    let module = init.iter().map(|s| s.name.as_str()).collect::<Vec<_>>().join(".");
                    Some((named(&module)?, Some(last.name.as_str())))
                };
                let used = whole.or_else(part);
                if let (Some((of, Some(word))), Role::Vocabulary) = (used, tree.is) {
                    out.offers.insert((tree.module, word), of);
                }
                out.uses.entry(tree.module).or_default().extend(used);
            }
        }
        out
    }

    /// The modules that may declare the word `name` which `m` writes, each once: those it uses, and those whose word one of
    /// these offers.
    pub(super) fn of_word<'a>(&'a self, m: ModuleId, name: &'a str) -> impl Iterator<Item = ModuleId> + 'a {
        let used = self.uses.get(&m).map_or(&[][..], Vec::as_slice);
        // `use errors.error;` says which of two is meant.
        let alone = used.iter().any(|(_, word)| *word == Some(name));
        let mut found: Vec<ModuleId> = used
            .iter()
            .filter(|(_, word)| if alone { *word == Some(name) } else { word.is_none() })
            .map(|(m, _)| *m)
            .collect();
        let mut at = 0;
        // What is offered may be offered already; in a cycle of `use`, which is refused later, none is met twice.
        while let Some(m) = found.get(at) {
            at += 1;
            if let Some(of) = self.offers.get(&(*m, name)).filter(|of| !found.contains(of)) {
                found.push(*of);
            }
        }
        found.into_iter().collect::<BTreeSet<_>>().into_iter()
    }
}
