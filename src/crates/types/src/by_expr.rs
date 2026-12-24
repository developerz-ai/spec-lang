//! What is known of some expressions, found by the number of the expression: the interpreter asks at every one it
//! evaluates, so an answer is one look and no search.

use spec_lang_ir::ExprId;

#[derive(Clone, Debug)]
pub(crate) struct ByExpr<T> {
    /// By the number of the expression: the place in `known` and one more, 0 where nothing is known.
    places: Vec<u32>,
    known: Vec<T>,
}

impl<T> Default for ByExpr<T> {
    fn default() -> Self {
        ByExpr { places: Vec::new(), known: Vec::new() }
    }
}

impl<T> ByExpr<T> {
    fn place(&self, e: ExprId) -> Option<usize> {
        (*self.places.get(e.index())? as usize).checked_sub(1)
    }

    pub(crate) fn get(&self, e: ExprId) -> Option<&T> {
        self.known.get(self.place(e)?)
    }

    /// Nothing is kept of an expression without a number.
    pub(crate) fn insert(&mut self, e: ExprId, x: T) {
        if e == ExprId::NONE {
            return;
        }
        if let Some(known) = self.place(e).and_then(|at| self.known.get_mut(at)) {
            *known = x;
            return;
        }
        if self.places.len() <= e.index() {
            self.places.resize(e.index() + 1, 0);
        }
        self.known.push(x);
        self.places[e.index()] = u32::try_from(self.known.len()).unwrap_or(0);
    }

    /// Nothing is known of `e` any more.
    pub(crate) fn remove(&mut self, e: ExprId) {
        if let Some(place) = self.places.get_mut(e.index()) {
            *place = 0;
        }
    }

    pub(crate) fn values(&self) -> impl Iterator<Item = &T> {
        self.places.iter().filter_map(|at| self.known.get((*at as usize).checked_sub(1)?))
    }

    pub(crate) fn values_mut(&mut self) -> impl Iterator<Item = &mut T> {
        self.known.iter_mut()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_known_last_is_found_and_what_was_removed_is_not() {
        let mut known = ByExpr::default();
        let [a, b, c] = [ExprId(7), ExprId(0), ExprId(3)];
        known.insert(a, "a");
        known.insert(b, "b");
        known.insert(a, "again");
        assert_eq!([known.get(a), known.get(b), known.get(c)], [Some(&"again"), Some(&"b"), None]);
        known.remove(b);
        known.remove(ExprId(100));
        assert_eq!(known.values().collect::<Vec<_>>(), [&"again"]);
        known.insert(b, "back");
        assert_eq!(known.get(b), Some(&"back"));
        assert_eq!(known.get(ExprId::NONE), None);
    }
}
