//! The locals of one body.

use crate::value::Value;
use spec_lang_ir::{ExprId, Name, Size, Ty, TyArg};
use spec_lang_types::TypeArg;
use std::borrow::Cow;
use std::rc::Rc;

/// Locals: parameters, `let`, `var`, loop and pattern bindings.
#[derive(Clone, Debug, Default)]
pub struct Env {
    /// What the generics of the declaration that is running are in this call.
    pub(super) targs: Vec<TyArg>,
    /// What a lambda saw where it was made, before everything it binds itself. Its calls share it.
    seen: Rc<Vec<(Name, Value)>>,
    vars: Vec<(Name, Value)>,
    /// What each `old(..)` of the declaration that is running was before its body.
    pub(super) olds: Vec<(ExprId, Value)>,
}

impl Env {
    /// No locals yet, in a body whose declaration has these arguments.
    pub fn of(targs: &[TyArg]) -> Env {
        Env { targs: targs.to_vec(), ..Env::default() }
    }

    pub(crate) fn targs(&self) -> &[TyArg] {
        &self.targs
    }

    /// The same for a call of so many parameters. There is room for a few locals more.
    pub(super) fn for_call(targs: Vec<TyArg>, params: usize) -> Env {
        Env { targs, vars: Vec::with_capacity(params + 4), ..Env::default() }
    }

    /// The locals of one call of a lambda that `saw` these.
    pub(super) fn of_lambda(targs: &[TyArg], saw: &Rc<Vec<(Name, Value)>>, params: usize) -> Env {
        Env { targs: targs.to_vec(), seen: saw.clone(), vars: Vec::with_capacity(params), olds: Vec::new() }
    }

    /// The locals as they are, for a lambda that is made here.
    pub(super) fn all(&self) -> Rc<Vec<(Name, Value)>> {
        if self.vars.is_empty() {
            return self.seen.clone();
        }
        Rc::new(self.iter().cloned().collect())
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

    pub fn push(&mut self, name: Name, v: Value) {
        self.vars.push((name, v));
    }

    /// So many locals are about to be bound.
    pub(crate) fn reserve(&mut self, more: usize) {
        self.vars.reserve(more);
    }

    /// The value of the local that was bound when there were `n`.
    pub(crate) fn nth(&self, n: usize) -> Option<&Value> {
        let own = n.checked_sub(self.seen.len());
        own.map_or_else(|| self.seen.get(n), |own| self.vars.get(own)).map(|(_, v)| v)
    }

    fn iter(&self) -> impl DoubleEndedIterator<Item = &(Name, Value)> {
        self.seen.iter().chain(&self.vars)
    }

    /// What the locals are, in the order they were bound.
    pub(crate) fn values(&self) -> Vec<Value> {
        self.iter().map(|(_, v)| v.clone()).collect()
    }

    pub(crate) fn named(&self) -> impl Iterator<Item = (Name, &Value)> {
        self.iter().map(|(name, v)| (*name, v))
    }

    pub fn get(&self, name: Name) -> Option<&Value> {
        self.iter().rev().find(|(n, _)| *n == name).map(|(_, v)| v)
    }

    /// Where the value of a local is kept. A lambda changes a copy of what it saw, each call its own.
    pub(crate) fn slot(&mut self, name: Name) -> Option<&mut Value> {
        if !self.seen.is_empty() && self.vars.iter().all(|(n, _)| *n != name) {
            self.vars.splice(..0, self.seen.iter().cloned());
            self.seen = Rc::default();
        }
        self.vars.iter_mut().rev().find(|(n, _)| *n == name).map(|(_, v)| v)
    }

    /// How many locals there are now, for [`Self::truncate`].
    pub(crate) fn mark(&self) -> usize {
        self.seen.len() + self.vars.len()
    }

    /// Forgets the locals bound since the mark.
    pub(crate) fn truncate(&mut self, mark: usize) {
        self.vars.truncate(mark.saturating_sub(self.seen.len()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two calls of one lambda, one of which writes what it saw inside a block.
    #[test]
    fn what_a_lambda_saw_is_written_in_its_own_copy() {
        let [n, m, x] = ["n", "m", "x"].map(Name::new);
        let mut around = Env::default();
        around.push(n, Value::Int(1));
        around.push(m, Value::Int(2));
        let saw = around.all();
        let mut call = Env::of_lambda(&[], &saw, 1);
        call.push(x, Value::Int(3));
        let block = call.mark();
        call.push(Name::new("inside"), Value::Int(4));
        if let Some(v) = call.slot(n) {
            *v = Value::Int(10);
        }
        call.truncate(block);
        assert_eq!(call.values(), [10, 2, 3].map(Value::Int));
        assert_eq!(call.named().map(|(n, _)| n).collect::<Vec<_>>(), [n, m, x]);
        assert_eq!(Env::of_lambda(&[], &saw, 1).get(n), Some(&Value::Int(1)));
        assert_eq!(around.get(n), Some(&Value::Int(1)));
    }
}
