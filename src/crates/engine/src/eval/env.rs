//! The locals of one body.

use crate::value::Value;
use spec_lang_ir::{Ty, TyArg};
use std::borrow::Cow;
use std::rc::Rc;

/// Locals: parameters, `let`, `var`, loop and pattern bindings.
#[derive(Clone, Debug, Default)]
pub struct Env {
    /// What the generics of the declaration that is running are in this call.
    pub(super) targs: Vec<TyArg>,
    pub(super) vars: Vec<(Rc<str>, Value)>,
}

impl Env {
    /// No locals yet, in a body whose declaration has these arguments.
    pub fn of(targs: &[TyArg]) -> Env {
        Env { targs: targs.to_vec(), vars: Vec::new() }
    }

    /// A type written in this body, its generic parameters replaced.
    pub fn ty<'t>(&self, written: &'t Ty) -> Cow<'t, Ty> {
        written.subst(&self.targs)
    }

    pub fn push(&mut self, name: &str, v: Value) {
        self.vars.push((Rc::from(name), v));
    }

    pub fn get(&self, name: &str) -> Option<&Value> {
        self.vars.iter().rev().find(|(n, _)| &**n == name).map(|(_, v)| v)
    }

    pub(crate) fn set(&mut self, name: &str, v: Value) -> bool {
        match self.vars.iter_mut().rev().find(|(n, _)| &**n == name) {
            Some(slot) => {
                slot.1 = v;
                true
            }
            None => false,
        }
    }

    pub(crate) fn mark(&self) -> usize {
        self.vars.len()
    }

    pub(crate) fn truncate(&mut self, mark: usize) {
        self.vars.truncate(mark);
    }
}
