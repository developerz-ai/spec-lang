//! The locals of one printed body: which name each spec-lang local has where the text stands, and names of the
//! printer's own that meet none of them.

use crate::names::free;
use std::collections::BTreeSet;

/// What a spec-lang local reads as, and what else the printer keeps of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Local<T> {
    /// A name, or a longer text: a pattern's binding read from its path.
    pub text: String,
    pub data: T,
}

/// Scopes, innermost last. No two names in sight are equal, so a language without shadowing, or with other rules for
/// it, prints right.
#[derive(Clone, Debug)]
pub struct Scopes<T> {
    join: &'static str,
    reserved: BTreeSet<String>,
    scopes: Vec<Scope<T>>,
}

#[derive(Clone, Debug)]
struct Scope<T> {
    locals: Vec<(String, Local<T>)>,
    taken: BTreeSet<String>,
}

impl<T> Default for Scope<T> {
    fn default() -> Self {
        Scope { locals: Vec::new(), taken: BTreeSet::new() }
    }
}

impl<T> Scopes<T> {
    /// One open scope. A second `base` is `base2`, or `base_2` when `join` is `_`.
    pub fn new(join: &'static str) -> Self {
        Scopes { join, reserved: BTreeSet::new(), scopes: vec![Scope::default()] }
    }

    /// A name no local of this body gets: a function of the module, an import.
    pub fn reserve(&mut self, name: impl Into<String>) {
        self.reserved.insert(name.into());
    }

    /// Whether a local or a reserved name in sight is called that.
    pub fn is_taken(&self, name: &str) -> bool {
        self.reserved.contains(name) || self.scopes.iter().any(|s| s.taken.contains(name))
    }

    pub fn push(&mut self) {
        self.scopes.push(Scope::default());
    }

    /// Ends a scope the language also ends (a function, braces): its names are free again.
    pub fn pop(&mut self) {
        self.close();
    }

    /// Ends a scope whose text stands among the statements around it: its locals are gone, its names stay taken.
    pub fn merge(&mut self) {
        let taken = self.close();
        self.innermost().taken.extend(taken);
    }

    fn close(&mut self) -> BTreeSet<String> {
        self.scopes.pop().map(|s| s.taken).unwrap_or_default()
    }

    fn innermost(&mut self) -> &mut Scope<T> {
        if self.scopes.is_empty() {
            self.scopes.push(Scope::default());
        }
        let last = self.scopes.len() - 1;
        &mut self.scopes[last]
    }

    /// Declares the local `spec`: `wanted`, numbered when that is taken.
    pub fn bind(&mut self, spec: &str, wanted: &str, data: T) -> String {
        let name = self.fresh(wanted);
        self.innermost().locals.push((spec.to_string(), Local { text: name.clone(), data }));
        name
    }

    /// The local `spec` reads as `text` from here on: a name chosen elsewhere, which is then taken, or an expression.
    pub fn bind_as(&mut self, spec: &str, text: impl Into<String>, data: T) {
        let text = text.into();
        let scope = self.innermost();
        scope.taken.insert(text.clone());
        scope.locals.push((spec.to_string(), Local { text, data }));
    }

    /// A name of the printer's own, taken until the scope ends.
    pub fn fresh(&mut self, base: &str) -> String {
        let name = free(base, self.join, |n| self.is_taken(n));
        self.innermost().taken.insert(name.clone());
        name
    }

    /// The local `spec` in sight. `None` is a bug of the printer or the lowering: report it, never print a guess.
    pub fn lookup(&self, spec: &str) -> Option<&Local<T>> {
        self.scopes.iter().rev().flat_map(|s| s.locals.iter().rev()).find(|(n, _)| n == spec).map(|(_, l)| l)
    }

    pub fn lookup_mut(&mut self, spec: &str) -> Option<&mut Local<T>> {
        let mut all = self.scopes.iter_mut().rev().flat_map(|s| s.locals.iter_mut().rev());
        all.find(|(n, _)| n == spec).map(|(_, l)| l)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text<'a>(s: &'a Scopes<()>, spec: &str) -> Option<&'a str> {
        s.lookup(spec).map(|l| l.text.as_str())
    }

    #[test]
    fn a_name_in_sight_is_not_given_again() {
        let mut s = Scopes::new("");
        s.reserve("add");
        assert_eq!(s.bind("add", "add", ()), "add2");
        assert_eq!(s.bind("n", "n", ()), "n");
        s.push();
        assert_eq!((s.bind("m", "n", ()).as_str(), s.fresh("n").as_str()), ("n2", "n3"));
        s.pop();
        assert_eq!((text(&s, "m"), text(&s, "n")), (None, Some("n")));
        assert_eq!(s.fresh("n"), "n2", "free again after the scope");
    }

    #[test]
    fn a_merged_scope_keeps_its_names() {
        let mut s = Scopes::new("_");
        s.push();
        s.bind("n", "n", ());
        s.merge();
        assert_eq!(text(&s, "n"), None);
        assert_eq!(s.bind("n", "n", ()), "n_2");
        assert_eq!(text(&s, "n"), Some("n_2"));
    }

    #[test]
    fn a_local_can_read_as_an_expression_and_carry_data() {
        let mut s = Scopes::new("");
        s.bind_as("left", "value.left", false);
        if let Some(l) = s.lookup_mut("left") {
            l.data = true;
        }
        assert_eq!(s.lookup("left"), Some(&Local { text: "value.left".into(), data: true }));
    }
}
