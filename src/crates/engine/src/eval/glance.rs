//! What stands somewhere already, read where it is: a local, a state, a part of one, a plain number. The interpreter
//! comes to these more often than to all the rest, and [`Interp::glance`] gives them without a copy of what is around
//! them.
//!
//! Nobody can tell. An evaluation step is spent for each expression on the way, and it nests as deep. Where anything is
//! out of the ordinary, a value that is not there, too few steps, a constant that is being made, there is no answer and
//! nothing is spent: [`Interp::eval`] goes the long way and says what is wrong.

use super::Env;
use crate::interp::Interp;
use crate::machine::Frame;
use crate::value::Value;
use spec_lang_ir::{Expr, ExprKind};
use spec_lang_types::{Member, Type};
use std::borrow::Cow;

impl Interp<'_> {
    /// The value of `e`, if all that it takes is to look.
    #[inline]
    pub(super) fn glance<'v>(&'v self, env: &'v Env, e: &Expr) -> Option<Cow<'v, Value>> {
        let (found, steps) = match &e.kind {
            ExprKind::Local(_) | ExprKind::State(_) | ExprKind::Prop { .. } => {
                let (v, steps) = self.stands(env, e)?;
                (Cow::Borrowed(v), steps)
            }
            ExprKind::Int(n) if matches!(self.typed.ty(e), None | Some(Type::Int(_))) => {
                (Cow::Owned(Value::Int(*n)), 1)
            }
            ExprKind::Bool(b) => (Cow::Owned(Value::Bool(*b)), 1),
            ExprKind::Variant { ty, tag } => (Cow::Owned(Value::Variant(*ty, *tag, self.nothing.clone())), 1),
            _ => return None,
        };
        self.looks(steps).then_some(found)
    }

    /// Where the value of `e` stands, and how many expressions lead there, each inside the next.
    fn stands<'v>(&'v self, env: &'v Env, e: &Expr) -> Option<(&'v Value, u32)> {
        match &e.kind {
            ExprKind::Local(name) => Some((env.get(*name)?, 1)),
            // A task reads a state once and keeps it.
            ExprKind::State(s) if !matches!(self.machine.frame, Frame::Task(_)) => {
                Some((self.world.states.get(s.index())?, 1))
            }
            ExprKind::Prop { recv, name } => {
                let (of, steps) = self.stands(env, recv)?;
                Some((self.part_of(recv, of, e, name)?, steps + 1))
            }
            _ => None,
        }
    }

    /// The part of `of`, the value of `recv`, that `e` reads by `name`, if it is one that `of` holds.
    fn part_of<'v>(&self, recv: &Expr, of: &'v Value, e: &Expr, name: &str) -> Option<&'v Value> {
        let member = self.typed.member(e)?;
        let of = match (of, member) {
            (Value::World(w), Member::WorldState(s)) => return w.world.states.get(s.index()),
            (Value::World(w), _) => w.world.states.get(self.typed.only_state(recv)?.index())?,
            _ => of,
        };
        match (of, member) {
            (Value::Record(t, fields), Member::Field { ty, index }) if t == ty => fields.get(*index as usize),
            (Value::Variant(t, tag, fields), Member::VariantField { ty, by_tag }) if t == ty => {
                fields.get((*by_tag.get(*tag as usize)?)? as usize)
            }
            (Value::Event(event), Member::EventArg { by_rule }) => {
                let rule = event.rule()?;
                let (_, at) = by_rule.iter().find(|(r, _)| *r == rule)?;
                event.args.get((*at)? as usize)
            }
            (Value::Step(step), Member::Trace) => match name {
                "event" => Some(&step.event),
                "reply" => Some(&step.reply),
                "before" => Some(&step.before),
                "after" => Some(&step.after),
                _ => None,
            },
            _ => None,
        }
    }
}
