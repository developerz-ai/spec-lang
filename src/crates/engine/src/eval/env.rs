//! The locals of one body.

use crate::value::Value;
use spec_lang_ir::{Size, Ty, TyArg};
use spec_lang_types::TypeArg;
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

    /// Type arguments written in this body, its own generic parameters replaced.
    pub(crate) fn args(&self, written: &[TyArg]) -> Vec<TyArg> {
        written.iter().map(|a| a.subst(&self.targs)).collect()
    }

    /// Type arguments that the typer found in this body: those nobody wrote, so without claims.
    pub(crate) fn found(&self, args: &[TypeArg]) -> Vec<TyArg> {
        args.iter().filter_map(|a| Some(a.written()?.subst(&self.targs))).collect()
    }

    /// What the value parameter `i` of the declaration is.
    pub(crate) fn size(&self, i: u32) -> Option<i128> {
        match self.targs.get(i as usize) {
            Some(TyArg::Size(Size::Is(n))) => Some(*n),
            _ => None,
        }
    }

    pub fn push(&mut self, name: &str, v: Value) {
        self.vars.push((Rc::from(name), v));
    }

    /// What the locals are, in the order they were bound.
    pub(crate) fn values(&self) -> Vec<Value> {
        self.vars.iter().map(|(_, v)| v.clone()).collect()
    }

    pub(crate) fn named(&self) -> impl Iterator<Item = (&str, &Value)> {
        self.vars.iter().map(|(name, v)| (&**name, v))
    }

    pub fn get(&self, name: &str) -> Option<&Value> {
        self.vars.iter().rev().find(|(n, _)| &**n == name).map(|(_, v)| v)
    }

    /// Where the value of a local is kept.
    pub(crate) fn slot(&mut self, name: &str) -> Option<&mut Value> {
        self.vars.iter_mut().rev().find(|(n, _)| &**n == name).map(|(_, v)| v)
    }

    pub(crate) fn mark(&self) -> usize {
        self.vars.len()
    }

    pub(crate) fn truncate(&mut self, mark: usize) {
        self.vars.truncate(mark);
    }
}
