//! `@memo(size: n)`: a call of a `fn` whose arguments came before gets the result it had (card, Budgets). A run begins
//! with none kept: what it goes through never hangs on another run.

use crate::error::Halted;
use crate::eval::Env;
use crate::interp::Interp;
use crate::value::Value;
use spec_lang_ir::{FnDecl, FnId, TyArg};
use spec_lang_world::Memo;

/// The results kept, of each `fn` and of each list of its type arguments.
pub(crate) type Memos = Vec<(FnId, Vec<TyArg>, Memo<Vec<Value>, Value>)>;

impl<'p> Interp<'p> {
    /// The result of this call of `d` if it is kept, else what `run` gives, kept when it is no failure.
    pub(crate) fn cached(
        &mut self,
        env: &mut Env,
        (f, d): (FnId, &'p FnDecl),
        run: impl FnOnce(&mut Self, &mut Env) -> Halted<Value>,
    ) -> Halted<Value> {
        let Some(memo) = &d.memo else { return run(self, env) };
        let args = env.values();
        let of = |m: &(FnId, Vec<TyArg>, _)| m.0 == f && m.1 == env.targs();
        let i = self.memos.iter().position(of).unwrap_or_else(|| {
            self.memos.push((f, env.targs().to_vec(), Memo::new(memo.size)));
            self.memos.len() - 1
        });
        if let Some(kept) = self.memos[i].2.get(&args) {
            return Ok(kept.clone());
        }
        let value = run(self, env)?;
        // They are only added to, so it is where it was.
        self.memos[i].2.keep(args, value.clone());
        Ok(value)
    }
}
