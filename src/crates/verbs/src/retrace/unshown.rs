//! Why no line of a log says what is in the store: a state that it holds has a label.

use spec_lang_ir::visit::named_types;
use spec_lang_ir::{Field, Label, LabelSet, Program, TypeDef, TypeId};
use std::collections::BTreeSet;

/// So many names are said.
const MOST: usize = 3;

/// The sentence, with what can be followed all the same.
pub(super) fn why(p: &Program) -> String {
    let labelled = labelled(p);
    let more = if labelled.len() > MOST { ", .." } else { "" };
    let some = labelled.iter().take(MOST).cloned().collect::<Vec<_>>().join(", ");
    format!(
        "the log never says what is in this store, for {some}{more} may be in it; it can be followed from a new store on, \
         up to the first call with something hidden"
    )
}

/// What has a label in the states and in the types that they name, each once: `Person.mail` (@pii).
fn labelled(p: &Program) -> Vec<String> {
    let mut found = Found::default();
    for s in &p.states {
        found.note(&s.info.name, &s.info.labels);
        named_types(&s.ty, &mut found.todo);
        while let Some(t) = found.todo.pop() {
            if found.seen.insert(t) {
                found.look(p, t);
            }
        }
    }
    found.names
}

#[derive(Default)]
struct Found {
    names: Vec<String>,
    todo: Vec<TypeId>,
    seen: BTreeSet<TypeId>,
}

impl Found {
    fn note(&mut self, name: &str, labels: &[Label]) {
        let labels = LabelSet::of(labels);
        if !labels.is_empty() {
            self.names.push(format!("`{name}` ({labels})"));
        }
    }

    fn look(&mut self, p: &Program, t: TypeId) {
        let (info, def) = (&p.ty(t).info, &p.ty(t).def);
        self.note(&info.name, &info.labels);
        match def {
            TypeDef::Record(of) => self.fields(&info.name, of),
            TypeDef::Sum(variants) => variants.iter().for_each(|v| self.fields(&v.name, &v.fields)),
            TypeDef::Alias(of) => named_types(of, &mut self.todo),
            TypeDef::Rules(_) => {}
        }
    }

    fn fields(&mut self, of: &str, fields: &[Field]) {
        for f in fields {
            self.note(&format!("{of}.{}", f.name), &f.labels);
            named_types(&f.ty, &mut self.todo);
        }
    }
}
