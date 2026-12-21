//! A function value: a lambda with the locals it captured, called with the machine.

use super::R;
use std::cmp::Ordering;
use std::rc::Rc;

/// A lambda's code: the machine and the tuple of arguments in, the result out.
type Code<P, A, B> = dyn Fn(&mut P, A) -> R<B>;

/// `P` is the machine, `A` the tuple of parameters, `B` the result. Equal only to itself (`==` on functions is never lowered).
pub struct Fun<P, A, B>(Rc<Code<P, A, B>>);

impl<P, A, B> Fun<P, A, B> {
    pub fn new(f: impl Fn(&mut P, A) -> R<B> + 'static) -> Self {
        Fun(Rc::new(f))
    }

    pub fn call(&self, m: &mut P, args: A) -> R<B> {
        (self.0)(m, args)
    }

    fn addr(&self) -> usize {
        Rc::as_ptr(&self.0).cast::<()>() as usize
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

impl<P, A, B> PartialEq for Fun<P, A, B> {
    fn eq(&self, other: &Self) -> bool {
        self.addr() == other.addr()
    }
}

impl<P, A, B> Eq for Fun<P, A, B> {}

impl<P, A, B> PartialOrd for Fun<P, A, B> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<P, A, B> Ord for Fun<P, A, B> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.addr().cmp(&other.addr())
    }
}
