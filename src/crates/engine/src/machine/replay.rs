//! `@idempotent(key)`: a second call with a key gets the first one's reply (card, Rules and effects).

use crate::error::{Halt, Halted};
use crate::eval::Env;
use crate::interp::Interp;
use crate::value::Value;
use spec_lang_ir::RuleDecl;

impl Interp<'_> {
    /// The reply kept under the key of this call, or `None`: the call runs.
    pub(crate) fn replay(&mut self, _env: &mut Env, rule: &RuleDecl) -> Halted<Option<Value>> {
        rule.idempotent.as_ref().map_or(Ok(None), |key| Err(Halt::unsupported(key.span, "`@idempotent`")))
    }

    /// Keep `reply` under the key of this call, which ran. The world holds it, so a caller that fails takes it back.
    pub(crate) fn keep_reply(&mut self, _env: &mut Env, rule: &RuleDecl, _reply: &Value) -> Halted<()> {
        rule.idempotent.as_ref().map_or(Ok(()), |key| Err(Halt::unsupported(key.span, "`@idempotent`")))
    }
}
