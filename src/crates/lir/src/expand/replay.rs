//! `@idempotent` on a rule: one that keeps the first reply under a key, around one that has everything else
//! (`README.md`, A call of a rule).

use super::make::{Making, Named, flat, id32, is_whole_call, named, place};
use crate::node::*;
use crate::program::*;
use crate::{LTy, Prim};
use spec_lang_ir::{RuleId, RuleKind, StateId};

/// Splits every such rule. `r` stays what is called: its parameters and its access, then the key; what it did runs in a
/// rule of the kernel, the first time. The tables of what is kept.
pub(super) fn split(m: &mut Making<'_>) -> Vec<StateId> {
    let mut tables = Vec::new();
    for r in 0..m.lir.rules.len() {
        let d = &mut m.lir.rules[r];
        if d.kind == RuleKind::Rule
            && let Some(replay) = d.replay.take()
        {
            tables.extend(one(m, RuleId(id32(r)), replay.key));
        }
    }
    tables
}

fn one(m: &mut Making<'_>, id: RuleId, key_of: Expr) -> Option<StateId> {
    let at = m.at(m.lir.rule(id).info.span, "idempotent");
    let locals = ["key", "known", "kept", "reply"].map(|n| m.unused(n));
    let [key, known, kept, reply] = locals;
    let d = m.lir.rule(id);
    let name = flat(&d.info);
    let params: Vec<Named> = d.params.iter().map(|p| (p.name.clone(), p.ty.clone())).collect();
    let result = d.result.clone();
    // By their names: a store outlives the program, and the next one may have them in another order.
    let args_shape = m.record(at, &format!("{}Args", super::kernel::upper(&name)), params.clone());

    let shape = m.record(
        at,
        &format!("{}Reply", super::kernel::upper(&name)),
        vec![named("args", args_shape.ty()), named("reply", result.clone())],
    );
    let table = LTy::map(key_of.ty.clone(), shape.ty());
    let replies = m.state(at, &format!("{name}_replies"), table.clone(), None);

    // What the rule did, but for its access, which stays with it.
    let first = m.rule(at, &format!("{name}_first"), &params, at.unit());
    let Ok([d, f]) = m.lir.rules.get_disjoint_mut([id.index(), first.index()]) else { return None };
    f.result = result.clone();
    f.result_check = d.result_check.take();
    f.guards = d.guards.extract_if(.., |g| g.kind != GuardKind::Access).collect();
    (f.pre, f.post, f.olds) = (std::mem::take(&mut d.pre), std::mem::take(&mut d.post), std::mem::take(&mut d.olds));
    f.uses.clone_from(&d.uses);
    f.first_of = Some(id);
    std::mem::swap(&mut f.body, &mut d.body);

    let args = at.record(&args_shape, at.locals(&params));
    let is_whole = is_whole_call(&key_of, &params);
    let (key, bind_key) = at.let_(&key, key_of);
    let all = at.state(replies, &table);
    let (known, bind) = at.let_(&known, at.prim(Prim::MapGet, vec![all, at.local(&key)], LTy::option(shape.ty())));
    let run = at.call_rule(first, at.locals(&params), result.clone());
    let (reply, bind_reply) = at.let_(&reply, run);
    let entry = place(PlaceRoot::State(replies), vec![PlaceStep::MapKey(at.local(&key))], shape.ty());
    let keep = at.assign(entry, at.record(&shape, vec![args.clone(), at.local(&reply)]));
    let run = at.value(vec![bind_reply, keep, at.ret(at.local(&reply))], result.clone());
    let old = named(&kept, shape.ty());
    let mut answer = at.field(&shape, at.local(&old), "reply");
    if !is_whole {
        let same = at.eq(at.field(&shape, at.local(&old), "args"), args);
        answer = at.if_else(same, answer, at.fail("KeyReused"));
    }
    let answer = at.if_some(m.lir.option_type, at.local(&known), &old.0, answer, run);
    let body = at.value(vec![bind_key, bind, at.ret(answer)], result);
    m.lir.rules[id.index()].body = Body::Expr(body);
    Some(replies)
}
