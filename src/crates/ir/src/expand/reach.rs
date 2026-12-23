//! Which modules' words a module may write, read off the text of its `use` items: nothing is declared yet. That an item
//! names nothing is said when it is resolved.

use crate::ids::ModuleId;
use crate::lower::Tree;
use crate::program::Module;
use std::collections::BTreeMap;

/// Per module, each module it uses, and the one word it takes of it when it says so: `use errors.error;`.
pub(super) struct Reach<'t>(BTreeMap<ModuleId, Vec<(ModuleId, Option<&'t str>)>>);

impl<'t> Reach<'t> {
    pub(super) fn of(trees: &'t [Tree], modules: &[Module]) -> Self {
        let named = |name: &str| modules.iter().find(|m| m.name == name).map(|m| m.id);
        let mut out: BTreeMap<ModuleId, Vec<(ModuleId, Option<&str>)>> = BTreeMap::new();
        for tree in trees {
            for u in &tree.file.uses {
                let whole = named(&u.path.dotted()).map(|m| (m, None));
                let part = || {
                    let (last, init) = u.path.segments.split_last()?;
                    let module = init.iter().map(|s| s.name.as_str()).collect::<Vec<_>>().join(".");
                    Some((named(&module)?, Some(last.name.as_str())))
                };
                out.entry(tree.module).or_default().extend(whole.or_else(part));
            }
        }
        Reach(out)
    }

    /// The modules whose word `name` the module `m` may write, each once.
    pub(super) fn of_word<'a>(&'a self, m: ModuleId, name: &'a str) -> impl Iterator<Item = ModuleId> + 'a {
        let used = self.0.get(&m).map_or(&[][..], Vec::as_slice);
        // `use errors.error;` says which of two is meant.
        let alone = used.iter().any(|(_, word)| *word == Some(name));
        let mut found: Vec<ModuleId> = used
            .iter()
            .filter(|(_, word)| if alone { *word == Some(name) } else { word.is_none() })
            .map(|(m, _)| *m)
            .collect();
        found.sort();
        found.dedup();
        found.into_iter()
    }
}
