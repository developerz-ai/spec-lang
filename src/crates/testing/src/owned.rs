//! What a trace hands to a parameter `own T`: a value that somebody owns in the world, never one that was made up. A
//! rule that wants more of them than there are is not called.

use spec_lang_engine::{Value, World};
use spec_lang_ir::{Mode, Program, RuleId, Ty, TypeId};
use spec_lang_world::Rng;
use std::borrow::Cow;
use std::collections::BTreeMap;

/// The parameters of `rule` that take an owned value, by their place, with its type.
fn wanted(p: &Program, rule: RuleId) -> impl Iterator<Item = (usize, TypeId)> {
    p.rule(rule).params.iter().enumerate().filter_map(|(i, x)| match (x.mode, &x.ty) {
        (Mode::Own, Ty::Named(ty, _)) => Some((i, *ty)),
        _ => None,
    })
}

/// Those of `rules` for which `world` has every owned value they want.
pub(crate) fn callable<'r>(p: &Program, rules: &'r [RuleId], world: &World) -> Cow<'r, [RuleId]> {
    let enough = |r: &RuleId| {
        let mut wants: BTreeMap<TypeId, usize> = BTreeMap::new();
        wanted(p, *r).for_each(|(_, ty)| *wants.entry(ty).or_default() += 1);
        wants.iter().all(|(ty, n)| world.live.get(ty).is_some_and(|live| live.len() >= *n))
    };
    if rules.iter().all(enough) {
        return Cow::Borrowed(rules);
    }
    Cow::Owned(rules.iter().copied().filter(enough).collect())
}

/// One value for each of them, no owned value twice.
pub(crate) fn draw(p: &Program, rule: RuleId, world: &World, rng: &mut Rng) -> BTreeMap<usize, Value> {
    let mut left = BTreeMap::new();
    let mut out = BTreeMap::new();
    for (i, ty) in wanted(p, rule) {
        let live: &mut Vec<Value> = left.entry(ty).or_insert_with(|| world.live.get(&ty).cloned().unwrap_or_default());
        let at = usize::try_from(rng.below(live.len().max(1) as u64)).unwrap_or(0);
        if at < live.len() {
            out.insert(i, live.remove(at));
        }
    }
    out
}

/// Whether somebody owns each value that `args` hands on, one owner each: a call that is made again after others were
/// left out may have lost it.
pub(crate) fn are_owned(p: &Program, rule: RuleId, args: &[Value], world: &World) -> bool {
    let mut left = BTreeMap::new();
    wanted(p, rule).all(|(i, ty)| {
        let live: &mut Vec<Value> = left.entry(ty).or_insert_with(|| world.live.get(&ty).cloned().unwrap_or_default());
        let at = args.get(i).and_then(|v| live.iter().position(|x| x == v));
        at.map(|at| live.remove(at)).is_some()
    })
}

/// Names for the owned values of a run, so that it can be written as a test: `let frame1 = alloc();`.
#[derive(Clone, Default)]
pub(crate) struct Names {
    held: Vec<(TypeId, Value, String)>,
    given: usize,
}

impl Names {
    /// The name of the value that `rule` takes as its `i`-th argument; from then on it has none.
    pub(crate) fn hand_on(&mut self, p: &Program, rule: RuleId, i: usize, v: &Value) -> Option<String> {
        let (_, ty) = wanted(p, rule).find(|(at, _)| *at == i)?;
        let at = self.held.iter().position(|(t, x, _)| *t == ty && x == v)?;
        Some(self.held.remove(at).2)
    }

    /// The number of the next name.
    pub(crate) fn next(&mut self) -> usize {
        self.given += 1;
        self.given
    }

    /// A name for what a call of `rule` gave, when its caller owns that.
    pub(crate) fn hold(&mut self, p: &Program, rule: RuleId, v: &Value) -> Option<String> {
        let rule = p.rule(rule);
        let (true, Some(Ty::Named(ty, _))) = (rule.result_own, &rule.result) else { return None };
        let name = format!("{}{}", p.ty(*ty).info.name.to_lowercase(), self.next());
        self.held.push((*ty, v.clone(), name.clone()));
        Some(name)
    }
}
