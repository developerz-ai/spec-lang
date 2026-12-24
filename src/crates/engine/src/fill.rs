//! What stands at the holes of a program while somebody looks for a body. A run that comes to a hole nobody fills stops
//! there as any other run does ([`Halt::hole`]), and leaves with whoever asks what it was made of.

use crate::error::{Halt, Halted};
use crate::eval::Env;
use crate::interp::Interp;
use crate::machine::Machine;
use crate::value::Value;
use crate::watch::{Place, place};
use crate::world::World;
use spec_lang_ir::Expr;
use spec_lang_syntax::Span;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::{Arc, PoisonError, RwLock};

/// An expression for a hole of the program that runs, by where the hole stands: a `?name`, or all of a declaration
/// without a body. The runs of every thread are told the same.
#[derive(Debug, Default)]
pub struct Fills(RwLock<BTreeMap<Place, Arc<Expr>>>);

impl Fills {
    /// From here on `body` stands at `hole`; nothing does with `None`.
    pub fn put(&self, hole: Span, body: Option<Arc<Expr>>) {
        let mut all = self.0.write().unwrap_or_else(PoisonError::into_inner);
        match body {
            Some(body) => all.insert(place(hole), body),
            None => all.remove(&place(hole)),
        };
    }

    fn at(&self, hole: Span) -> Option<Arc<Expr>> {
        self.0.read().unwrap_or_else(PoisonError::into_inner).get(&place(hole)).cloned()
    }
}

/// A run at a hole: its locals, its world, and who answers for each handler.
#[derive(Clone, Debug)]
pub struct Reached {
    pub env: Env,
    pub world: World,
    handlers: Vec<Vec<Value>>,
    machine: Machine,
}

/// The runs that came to one hole, the first so many.
#[derive(Debug)]
pub(crate) struct AtHole {
    pub(crate) hole: Place,
    pub(crate) most: usize,
    pub(crate) reached: RefCell<Vec<Reached>>,
    /// What the hole gives the first time, the second and so on. Where nothing is said any more a run ends there.
    pub(crate) answers: RefCell<Vec<Value>>,
}

impl<'p> Interp<'p> {
    /// What the hole gives here: what somebody put there, else what it was told to answer, else the end of the run.
    pub(crate) fn at_hole(&mut self, env: &mut Env, hole: &str, span: Span) -> Halted<Value> {
        let mut answer = None;
        if let Some(at) = self.watch.as_ref().and_then(|w| w.at_hole.as_ref()).filter(|at| at.hole == place(span)) {
            let mut reached = at.reached.borrow_mut();
            answer = at.answers.borrow().get(reached.len()).cloned();
            if reached.len() < at.most {
                let frame = self.machine.frame.clone();
                let machine = Machine { frame, caller: self.machine.caller.clone(), ..self.machine.fork() };
                let (world, handlers) = (self.world.clone(), self.handlers.clone());
                reached.push(Reached { env: env.clone(), world, handlers, machine });
            }
        }
        if let Some(body) = self.fills.as_ref().and_then(|f| f.at(span)) {
            let mark = env.mark();
            // Not `eval_often`: bodies put together from the same operation have the same number, and it goes by that.
            let gives = self.eval(env, &body);
            env.truncate(mark);
            return gives;
        }
        if let Some(v) = answer {
            return Ok(v);
        }
        Err(Halt::hole(hole, span))
    }

    /// One that stands where a run came to a hole. What it takes counts for nobody.
    pub fn standing(&self, at: &Reached) -> Interp<'p> {
        let mut it = self.aside();
        it.world = at.world.clone();
        it.handlers = at.handlers.clone();
        it.machine = at.machine.clone();
        it
    }
}
