//! The calls that a program's own rows and tests make. They come where drawn values seldom do: past a guard, to a text
//! that parses, into a world that a few calls have made.

use super::machine::{Env, Halted, Machine};
use super::run::{Ctx, run_from};
use super::value::Value;
use crate::node::Expr;
use crate::program::{CaseTarget, CheckWhat, Kernel, Lir};
use spec_lang_ir::{FnId, RuleId};
use spec_lang_world::{Config, Rng};
use std::collections::BTreeMap;

/// How many calls are kept of one function or rule: any of all that were made, each as likely.
const KEPT: usize = 200;
/// The steps of one test here. What it calls after them is not heard.
const STEPS: u64 = 200_000;

/// A call: the values of the parameters, and the world it began in.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Call<'l> {
    pub args: Vec<Value<'l>>,
    pub world: Vec<Value<'l>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Callee {
    Fn(FnId),
    Rule(RuleId),
}

/// What was called, and how.
#[derive(Debug)]
pub struct Heard<'l> {
    /// With how many calls there were.
    calls: BTreeMap<Callee, (u64, Vec<Call<'l>>)>,
    rng: Rng,
}

impl<'l> Heard<'l> {
    /// The calls of the rows and tests of a program. Its laws and properties draw their values, as others do.
    pub fn of(lir: &'l Lir) -> Self {
        let mut heard = Heard { calls: BTreeMap::new(), rng: Rng::new(0) };
        let mut ctx = Ctx::new(lir, Config::default(), None);
        for check in &lir.checks {
            let (test, args) = match &check.what {
                CheckWhat::Case { target: CaseTarget::Fn(f), args, .. } => {
                    let Ok(m) = ctx.machine() else { continue };
                    heard = heard.during(m, |m| {
                        let args = values(m, args)?;
                        m.call_fn(*f, args).map(drop)
                    });
                    continue;
                }
                CheckWhat::Case { target: CaseTarget::Test(t), args, .. } => (*t, &args[..]),
                CheckWhat::Test(t) => (*t, &[][..]),
                CheckWhat::Property(_) | CheckWhat::Law(_) => continue,
            };
            let Ok(m) = ctx.given(test) else { continue };
            heard = heard.during(m, |m| {
                let args = values(m, args)?;
                run_from(m, test, args, ctx.cfg);
                Ok(())
            });
        }
        for (_, calls) in heard.calls.values_mut() {
            calls.sort_unstable();
            calls.dedup();
        }
        heard
    }

    /// Different calls of `who`, in the order of their values.
    pub fn calls(&self, who: Callee) -> &[Call<'l>] {
        self.calls.get(&who).map_or(&[], |(_, calls)| calls)
    }

    /// Hears what `run` calls. Whether it passes is for `test` to say.
    fn during(self, m: Machine<'l>, run: impl FnOnce(&mut Machine<'l>) -> Halted<'l, ()>) -> Self {
        let mut m = m.within(STEPS);
        m.heard = Some(Box::new(self));
        drop(run(&mut m));
        m.heard.take().map_or_else(|| Heard { calls: BTreeMap::new(), rng: Rng::new(0) }, |heard| *heard)
    }

    fn hear(&mut self, who: Callee, call: impl FnOnce() -> Call<'l>) {
        let (count, calls) = self.calls.entry(who).or_default();
        *count += 1;
        if calls.len() < KEPT {
            calls.push(call());
        } else if let Some(old) = usize::try_from(self.rng.below(*count)).ok().and_then(|i| calls.get_mut(i)) {
            *old = call();
        }
    }
}

fn values<'l>(m: &mut Machine<'l>, args: &'l [Option<Expr>]) -> Halted<'l, Vec<Option<Value<'l>>>> {
    args.iter().map(|a| a.as_ref().map(|e| m.eval(&mut Env::default(), e)).transpose()).collect()
}

impl<'l> Machine<'l> {
    /// `who` is called with what `env` holds. Of the kernel's own nobody asks for a call, and each has a world.
    pub(super) fn is_called(&mut self, who: Callee, env: &Env<'l>) {
        let lir = self.lir;
        let own = |k: &Kernel| match who {
            Callee::Fn(f) => lir.func(f).info.module == lir.rule(k.take).info.module,
            Callee::Rule(r) => lir.rule(r).info.module == lir.rule(k.take).info.module,
        };
        if let Some(heard) = &mut self.heard
            && !lir.kernel.as_ref().is_some_and(own)
        {
            let args = || env.vars.iter().map(|(_, v)| v.clone()).collect();
            heard.hear(who, || Call { args: args(), world: self.world.clone() });
        }
    }
}
