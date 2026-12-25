//! A function value: a lambda with the locals it captured, called with the machine.

use super::R;
use std::rc::Rc;

/// A lambda's code: the machine and the tuple of arguments in, the result out.
type Code<P, A, B> = dyn Fn(&mut P, A) -> R<B>;

/// `P` is the machine, `A` the tuple of parameters, `B` the result. It has no `==` and no order: no program compares two.
pub struct Fun<P, A, B>(Rc<Code<P, A, B>>);

impl<P, A, B> Fun<P, A, B> {
    pub fn new(f: impl Fn(&mut P, A) -> R<B> + 'static) -> Self {
        Fun(Rc::new(f))
    }

    pub fn call(&self, m: &mut P, args: A) -> R<B> {
        (self.0)(m, args)
    }
}

impl<P, A, B> Clone for Fun<P, A, B> {
    fn clone(&self) -> Self {
        Fun(Rc::clone(&self.0))
    }
}

impl<P, A, B> std::fmt::Debug for Fun<P, A, B> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("<function>")
    }
}
