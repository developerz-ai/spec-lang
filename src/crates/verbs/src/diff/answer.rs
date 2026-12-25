//! A question that two programs answer otherwise, said in the values of each: what a test of either could write down.

use super::ask::{Asks, Call, Differs, Duo, Spot};
use super::look::Found;
use super::pair::Which;
use crate::gave::Gave;
use spec_lang_engine::{Interp, Value, World};
use spec_lang_ir::*;
use std::collections::BTreeMap;

/// A call, or a pretend and what it is told.
#[derive(Clone, Debug)]
pub(crate) struct Called {
    pub(crate) to: DeclRef,
    /// `None` where it takes its default.
    pub(crate) args: Vec<Option<Value>>,
}

/// The question as one program is asked it, and what that one does.
#[derive(Clone, Debug)]
pub(crate) struct Answer {
    /// The pretends that answer in place of those that do so unasked.
    pub(crate) given: Vec<Called>,
    /// The world of the program at its beginning.
    pub(crate) initial: World,
    /// The world it starts in, where that is not the initial one.
    pub(crate) world: Option<World>,
    /// What is called first.
    pub(crate) before: Vec<Called>,
    /// The time when it is asked, in nanoseconds since the world began.
    pub(crate) now: i128,
    pub(crate) call: Called,
    pub(crate) gave: Gave,
    /// The other program replies the same: only what is left behind tells the two apart.
    pub(crate) is_alike: bool,
    /// What it leaves behind where the other leaves something else.
    pub(crate) left: Vec<Left>,
}

/// Something that a test can read when the call is done.
#[derive(Clone, Debug)]
pub(crate) struct Left {
    pub(crate) place: Place,
    /// Those of the place.
    pub(crate) labels: LabelSet,
    /// Of a map: the key of the one entry it is about.
    pub(crate) key: Option<Value>,
    /// `None` for an entry that is not there.
    pub(crate) value: Option<Value>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Place {
    State(StateId),
    /// What a handler shows of what it was sent: `out.text`.
    Shown(Effect),
}

impl Place {
    pub(crate) fn name(self, p: &Program) -> String {
        match self {
            Place::State(s) => p.qualified(&p.state(s).info),
            Place::Shown(e) => p.effect_name(e),
        }
    }
}

/// What each program does; `None` where that is nothing a test could ask: a trace of a law, or a value that one of them
/// has no place for.
pub(super) fn answers(duo: &Duo<'_>, f: &Found) -> Option<[Answer; 2]> {
    let Asks::Call(call) = &f.case.asks else { return None };
    let at_first = [duo.interp(Which::Old).ok()?.world, duo.interp(Which::New).ok()?.world];
    let is_alike = duo.alike(&f.apart.gave).ok()?;
    // Who owns a value is read by laws alone.
    let sent = sent(duo, f)?;
    let of = |w: Which| {
        let side = f.case.side;
        let called = |c: &Call| duo.args(w, side, c).ok().map(|(to, args)| Called { to, args });
        let world = match &f.case.world {
            Some(world) if w != side => Some(duo.shapes.world(side, world, &at_first).ok()?),
            world => world.clone(),
        };
        let states =
            f.apart.differs.iter().filter_map(|d| if let Spot::State(s) = d.spot { Some((s, d)) } else { None });
        let mut left = states.map(|(s, d)| in_a_state(duo, w, s, d)).collect::<Option<Vec<_>>>()?;
        left.extend(sent[w.i()].iter().cloned());
        Some(Answer {
            given: f.case.given.iter().map(called).collect::<Option<_>>()?,
            world: world.filter(|world| world.states != at_first[w.i()].states),
            initial: at_first[w.i()].clone(),
            before: f.case.before.iter().map(called).collect::<Option<_>>()?,
            now: f.case.now,
            call: called(call)?,
            gave: f.apart.gave[w.i()].clone(),
            is_alike,
            left,
        })
    };
    Some([of(Which::Old)?, of(Which::New)?])
}

/// What `w` has in the state that the new program calls `new`.
fn in_a_state(duo: &Duo<'_>, w: Which, new: StateId, d: &Differs) -> Option<Left> {
    let state = if w == Which::New { new } else { duo.pairs.state(Which::New, new)? };
    let key = match (&d.keys[w.i()], &d.keys[w.other().i()]) {
        (Some(key), _) => Some(key.clone()),
        (None, Some(there)) => Some(duo.shapes.carry(w.other(), there).ok()?),
        (None, None) => None,
    };
    Some(Left { place: Place::State(state), labels: d.labels, key, value: d.values[w.i()].clone() })
}

/// What a test reads of the handlers that were sent something else, where that is not alike: `out.text`. What a handler
/// keeps has labels, and so has whatever is made of it.
fn sent(duo: &Duo<'_>, f: &Found) -> Option<[Vec<Left>; 2]> {
    let mut labels = BTreeMap::<HandlerId, LabelSet>::new();
    for d in &f.apart.differs {
        if let Spot::Sent(handler) = d.spot {
            let of = labels.entry(handler).or_insert(LabelSet::NONE);
            *of = of.join(d.labels);
        }
    }
    let mut out = [Vec::new(), Vec::new()];
    if labels.is_empty() {
        return Some(out);
    }
    let (_, [mut old, mut new]) = duo.asked(&f.case).ok()?;
    for (there, labels) in labels {
        let Some(DeclRef::Handler(here)) = duo.pairs.there(Which::New, DeclRef::Handler(there)) else { continue };
        let ops = [(Which::Old, here), (Which::New, there)].map(|(w, h)| read_alone(duo.pairs.program(w), h));
        for (name, place) in &ops[0] {
            let Some((_, there)) = ops[1].iter().find(|(other, _)| other == name) else { continue };
            let (Some(a), Some(b)) = (shown(&mut old, *place), shown(&mut new, *there)) else { continue };
            if duo.shapes.shared(Which::Old, &a).ok()? != duo.shapes.shared(Which::New, &b).ok()? {
                for (out, (place, v)) in out.iter_mut().zip([(*place, a), (*there, b)]) {
                    out.push(Left { place: Place::Shown(place), labels, key: None, value: Some(v) });
                }
            }
        }
    }
    Some(out)
}

/// The operations of a handler that are read and take nothing: nobody knows what to give the others.
fn read_alone(p: &Program, handler: HandlerId) -> Vec<(&str, Effect)> {
    let ops = (0..).zip(&p.handler(handler).ops).filter(|(_, op)| op.params.is_none());
    ops.map(|(op, of)| (of.name.as_str(), Effect { handler, op })).collect()
}

fn shown(it: &mut Interp<'_>, place: Effect) -> Option<Value> {
    let at = it.prog.handler(place.handler).info.span;
    it.eval_closed(&Expr::new(ExprKind::EffectRead(place), at)).ok()
}
