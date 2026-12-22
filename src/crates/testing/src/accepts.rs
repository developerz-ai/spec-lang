//! Which rules a program lets anybody call. A law holds of a program that refuses everything, so whoever makes a law
//! green asks this too.

use crate::runner::Runner;
use crate::scenario::Ctx;
use crate::trace::generate;
use spec_lang_engine::Value;
use spec_lang_ir::laws::{called, start_rules};
use spec_lang_ir::{DeclRef, LawId, OK_TAG, RuleId, mentions};
use spec_lang_world::{Rng, seed_for};
use std::collections::BTreeSet;

/// Traces from reached worlds, as long as a law's.
const TRACES: u64 = 20;

impl Runner<'_> {
    /// The rules in the trace of `l` that were called and not refused at least once.
    pub fn accepts(&self, l: LawId) -> BTreeSet<RuleId> {
        let ctx = self.ctx();
        let ctx = Ctx::new(ctx.program, ctx.cfg).studied(&mentions(ctx.prog, DeclRef::Law(l)));
        let law = ctx.prog.law(l);
        let Some((_, traced)) = law.trace() else { return BTreeSet::new() };
        let (calls, prefix) = (called(ctx.prog, traced), start_rules(ctx.prog, traced));
        let name = ctx.prog.qualified(&law.info);
        let run = |i| generate(&ctx, &mut Rng::new(seed_for(ctx.cfg.seed, &name, i)), &calls, &prefix, None, i).ok();
        let steps = (0..TRACES).filter_map(run).flat_map(|t| t.steps);
        steps.filter(|(_, reply)| matches!(reply, Value::Variant(_, OK_TAG, _))).filter_map(|(e, _)| e.rule()).collect()
    }
}
