//! `@pre`, `@post` and `old`: what a call needs and what it promises (card, Notes).

use super::Env;
use crate::error::{Halt, Halted};
use crate::interp::Interp;
use crate::value::Value;
use spec_lang_ir::{Contract, DeclInfo, Expr};
use spec_lang_syntax::Span;

impl Interp<'_> {
    /// Every `@pre` holds of the arguments, or the caller broke it.
    pub(crate) fn check_pre(&mut self, _env: &mut Env, _decl: &DeclInfo, pre: &[Contract]) -> Halted<()> {
        pre.first().map_or(Ok(()), |c| Err(Halt::unsupported(c.span, "`@pre`")))
    }

    /// What each `old(e)` of `post` is before the body, kept in the locals of the call.
    pub(crate) fn save_old(&mut self, _env: &mut Env, post: &[Contract]) -> Halted<()> {
        post.first().map_or(Ok(()), |c| Err(Halt::unsupported(c.span, "`@post`")))
    }

    /// `old(e)`: what [`Self::save_old`] kept.
    pub(crate) fn old(&mut self, _env: &mut Env, _e: &Expr, span: Span) -> Halted<Value> {
        Err(Halt::unsupported(span, "`old`"))
    }

    /// Every `@post` holds of the result, or the body broke its promise.
    pub(crate) fn check_post(
        &mut self,
        _env: &mut Env,
        _decl: &DeclInfo,
        post: &[Contract],
        _result: &Value,
    ) -> Halted<()> {
        post.first().map_or(Ok(()), |c| Err(Halt::unsupported(c.span, "`@post`")))
    }
}
