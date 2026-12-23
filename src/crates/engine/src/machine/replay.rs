//! `@idempotent(key)`: a second call with a key gets the first one's reply (card, Rules and effects). The world holds the
//! replies, so a caller that fails takes back what it kept.

use crate::error::{Halt, Halted};
use crate::eval::Env;
use crate::interp::Interp;
use crate::value::Value;
use crate::world::Stored;
use spec_lang_ir::{RuleDecl, RuleId};
use std::rc::Rc;

/// The key of a call and what it was called with, from before its body could change what the key is made of.
#[derive(Debug)]
pub(crate) struct Keyed {
    key: (RuleId, Value),
    args: Rc<Vec<Value>>,
}

impl Interp<'_> {
    /// The key of this call, whose arguments are all that `env` holds yet; `None` for a rule without one.
    pub(crate) fn keyed(&mut self, env: &mut Env, r: RuleId, rule: &RuleDecl) -> Halted<Option<Keyed>> {
        let Some(key) = &rule.idempotent else { return Ok(None) };
        let args = Rc::new(env.values());
        Ok(Some(Keyed { key: (r, self.eval(env, key)?), args }))
    }

    /// The reply kept under the key, `None` when the call has to run. With other arguments it is `KeyReused`.
    pub(crate) fn replay(&self, call: &Keyed) -> Halted<Option<Value>> {
        match self.world.flight.replies.get(&call.key) {
            None => Ok(None),
            Some(first) if first.args == call.args => Ok(Some(first.reply.clone())),
            Some(_) => Err(Halt::fail("KeyReused")),
        }
    }

    /// Keep the reply of a call that ran and held. One that failed is not kept: it may be tried again.
    pub(crate) fn keep_reply(&mut self, call: Keyed, reply: &Value) {
        let kept = Stored { args: call.args, reply: reply.clone() };
        Rc::make_mut(&mut self.world.flight).replies.insert(call.key, kept);
    }
}
