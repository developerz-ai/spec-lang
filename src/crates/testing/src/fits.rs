//! How the types of a program are drawn: how deep each nests, and the texts that the patterns of one leave.

use spec_lang_ir::{Patterned, Program, Regex, Shapes, Ty};
use spec_lang_world::Walk;
use std::cell::{OnceCell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;

pub(crate) struct Fits<'p> {
    prog: &'p Program,
    pub(crate) shapes: Shapes,
    /// Of the types that were drawn so far; `None`: no pattern says what its values are.
    walks: RefCell<BTreeMap<Ty, Option<Rc<Walk>>>>,
    patterns: OnceCell<Vec<Arc<Regex>>>,
}

impl<'p> Fits<'p> {
    pub(crate) fn of(prog: &'p Program) -> Self {
        Fits { prog, shapes: Shapes::of(prog), walks: RefCell::default(), patterns: OnceCell::new() }
    }

    /// The patterns that a type asks a text for.
    pub(crate) fn patterns(&self) -> &[Arc<Regex>] {
        self.patterns.get_or_init(|| self.prog.claimed_patterns())
    }

    /// The walk that draws a `ty`, a text with a pattern. One that no text is has none: it is drawn as if it had no
    /// pattern, and the claim says no to all of them.
    pub(crate) fn walk(&self, ty: &Ty) -> Option<Rc<Walk>> {
        if let Some(walk) = self.walks.borrow().get(ty) {
            return walk.clone();
        }
        let walk = match self.prog.fitting(ty) {
            Some(Patterned::Texts(fitting)) => Some(Rc::new(Walk::new(fitting))),
            Some(Patterned::Nothing) | None => None,
        };
        self.walks.borrow_mut().insert(ty.clone(), walk.clone());
        walk
    }
}
