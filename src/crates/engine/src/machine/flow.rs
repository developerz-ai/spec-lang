//! Flows: which moves between the variants of a sum are legal, and who may make them (card, `@edge`).
//!
//! Every write to a state is looked at by itself, after it was made: the records of a flow that it touched, as they were
//! and as they are.

use super::{Frame, Refusal, RefusedBy};
use crate::error::{Halt, Halted};
use crate::eval::{Env, Key, part};
use crate::interp::Interp;
use crate::value::Value;
use crate::world::FlowPlace;
use spec_lang_ir::*;
use std::collections::BTreeMap;

/// The records of one [`Stand`] below a place, by the keys on the way to each.
type Records = BTreeMap<Vec<Value>, Value>;

/// What a write is about to touch, as it is before.
pub(crate) struct Touched {
    state: StateId,
    of: Vec<Held>,
    /// All of the state, where somebody may have to be asked about it.
    was: Option<Value>,
}

struct Held {
    /// The number of the stand.
    stand: u32,
    /// How many keys of the written place lead to what holds the records.
    keys: usize,
    /// How many hops of the stand they are.
    hops: usize,
    /// The field of the flow itself is written: a move, whatever it held.
    is_move: bool,
    before: Records,
}

impl<'p> Interp<'p> {
    /// Who may make the moves that the body certainly tries is asked before any guard. A place that is not there, or a move
    /// that is not legal, is for the guards and the body to say.
    pub(crate) fn entry_moves(&mut self, env: &mut Env, r: RuleId, moves: &[EntryMove]) -> Halted<()> {
        for m in moves {
            let flow = self.prog.flow(m.flow);
            if !flow.edges.iter().any(|e| e.via == Some(r) && e.by.is_some()) {
                continue;
            }
            let PlaceRoot::State(state) = m.place.root else { continue };
            let keys = match self.keys(env, &m.place) {
                Ok(keys) => keys,
                Err(Halt::Fail(_)) => continue,
                Err(h) => return Err(h),
            };
            let Some(row) = self.lies_at(state, &keys[..keys.len().saturating_sub(1)]) else { continue };
            let Some(from) = tag(&row, flow) else { continue };
            let takes = |e: &&Edge| e.via == Some(r) && e.from == from && m.to.is_none_or(|to| e.to == to);
            // Those of one rule out of one variant ask the same: the check stage has seen to it.
            let Some((n, edge)) = flow.edges.iter().enumerate().find(|(_, e)| takes(e)) else { continue };
            self.may_take(env, m.flow, next_id(n), edge, &row)?;
            let stands = self.stands.clone();
            let stand = stands.iter().position(|s| s.flow == m.flow && s.reach(self.prog, &m.place) == Reach::Field);
            if let Some(stand) = stand {
                self.machine.asked.push((FlowPlace { stand: next_id(stand), path: path(&keys) }, from));
            }
        }
        Ok(())
    }

    /// The records that a write at `place` can move, as they are now. `None`: none.
    pub(crate) fn touched(&self, place: &Place, keys: &[Key]) -> Option<Touched> {
        let PlaceRoot::State(state) = place.root else { return None };
        let r = self.mover();
        let mut out = Touched { state, of: Vec::new(), was: None };
        for (i, stand) in self.stands.iter().enumerate().filter(|(_, s)| s.state == state) {
            let (keys_in, hops, is_move) = match stand.reach(self.prog, place) {
                Reach::None => continue,
                Reach::Field => (keys.len() - 1, stand.hops.len(), true),
                Reach::Around(hops) => (keys.len(), hops, false),
            };
            let mut before = Records::new();
            if let Some(v) = self.lies_at(state, &keys[..keys_in]) {
                records(&v, &stand.hops[hops..], &mut path(&keys[..keys_in]), &mut before);
            }
            if out.was.is_none() && self.prog.flow(stand.flow).edges.iter().any(|e| e.via == r && e.by.is_some()) {
                out.was = self.world.states.get(state.index()).cloned();
            }
            out.of.push(Held { stand: next_id(i), keys: keys_in, hops, is_move, before });
        }
        (!out.of.is_empty()).then_some(out)
    }

    /// A state was written: every record of a flow in it that has another variant now made a legal move.
    pub(crate) fn moved(&mut self, env: &Env, keys: &[Key], touched: &Touched) -> Halted<()> {
        let stands = self.stands.clone();
        for held in &touched.of {
            let Some(stand) = stands.get(held.stand as usize) else { continue };
            let flow = self.prog.flow(stand.flow);
            let mut after = Records::new();
            if let Some(v) = self.lies_at(touched.state, &keys[..held.keys]) {
                records(&v, &stand.hops[held.hops..], &mut path(&keys[..held.keys]), &mut after);
            }
            for (path, row) in after {
                // One that appears may have any variant.
                let Some(was) = held.before.get(&path) else { continue };
                let (Some(from), Some(to)) = (tag(was, flow), tag(&row, flow)) else { continue };
                if held.is_move || from != to {
                    let place = FlowPlace { stand: held.stand, path };
                    self.makes_move(env, stand.flow, &place, (from, to), was, touched)?;
                }
            }
        }
        Ok(())
    }

    /// The rule under way moves the record that was `row` from one variant to another.
    fn makes_move(
        &mut self,
        env: &Env,
        f: FlowId,
        place: &FlowPlace,
        (from, to): (u32, u32),
        row: &Value,
        touched: &Touched,
    ) -> Halted<()> {
        let flow = self.prog.flow(f);
        let r = self.mover();
        let found =
            flow.edges.iter().enumerate().find(|(_, e)| e.via.is_some() && (e.via, e.from, e.to) == (r, from, to));
        let Some((n, edge)) = found else {
            let by = RefusedBy::Move { flow: f, from, to };
            return Err(self.refused(Halt::fail("IllegalMove"), by));
        };
        let was_asked = self.machine.asked.iter().any(|(p, was)| p == place && *was == from);
        if edge.by.is_some() && !was_asked {
            // Of the world as it was: the write is made, and whoever is asked must not see it.
            let root = touched.state.index();
            let written = touched.was.as_ref().map(|was| std::mem::replace(&mut self.world.states[root], was.clone()));
            let answer = self.may_take(env, f, next_id(n), edge, row);
            if let Some(written) = written {
                self.world.states[root] = written;
            }
            answer?;
        }
        self.machine.edges.insert((f, next_id(n)));
        Ok(())
    }

    /// Whether the caller of the rule may take `edge`, the `n`-th of `f`, with a record that is `row`. A subject that fails
    /// is one that says no.
    fn may_take(&mut self, env: &Env, f: FlowId, n: u32, edge: &Edge, row: &Value) -> Halted<()> {
        let Some(by) = edge.by else { return Ok(()) };
        let mut args = vec![env.get(Name::new("by")).cloned()];
        args.extend(by.takes_row.then(|| Some(row.clone())));
        let answer = self.call_fn(by.f, &[], args);
        let may = match &answer {
            Ok(v) => *v == Value::Bool(true),
            Err(Halt::Fail(_)) => false,
            Err(_) => return answer.map(|_| ()),
        };
        self.went(edge.span, &Value::Bool(may));
        self.decides("edge", edge.span, &Value::Bool(may));
        if may { Ok(()) } else { Err(self.refused(Halt::fail("Forbidden"), RefusedBy::Edge { flow: f, edge: n })) }
    }

    /// `h`, a failure, and what refused it.
    fn refused(&mut self, h: Halt, by: RefusedBy) -> Halt {
        if let (Halt::Fail(failure), Some(rule)) = (&h, self.mover()) {
            self.machine.refusal = Some(Refusal { failure: failure.clone(), rule, by });
        }
        h
    }

    /// The innermost rule under way: a write is its own, whoever called it.
    fn mover(&self) -> Option<RuleId> {
        if let Frame::Rule(r) = self.machine.frame { Some(r) } else { None }
    }

    /// What the keys lead to in a state, if it is there.
    fn lies_at(&self, state: StateId, keys: &[Key]) -> Option<Value> {
        keys.iter().try_fold(self.world.states.get(state.index())?.clone(), |v, k| part(self.prog, &v, k))
    }
}

/// The keys of maps among the keys of a place.
fn path(keys: &[Key]) -> Vec<Value> {
    keys.iter().filter_map(|k| if let Key::Index(k) = k { Some(k.clone()) } else { None }).collect()
}

/// The variant that the record `row` has.
fn tag(row: &Value, flow: &FlowDecl) -> Option<u32> {
    let Value::Record(_, fields) = row else { return None };
    match fields.get(flow.field as usize)? {
        Value::Variant(_, tag, _) => Some(*tag),
        _ => None,
    }
}

/// Every record that `hops` lead to from `v`, with the keys on the way behind those of `at`.
fn records(v: &Value, hops: &[Hop], at: &mut Vec<Value>, out: &mut Records) {
    let Some((hop, rest)) = hops.split_first() else {
        out.insert(at.clone(), v.clone());
        return;
    };
    let next = match (hop, v) {
        (Hop::Field(i), Value::Record(_, fields)) => fields.get(*i as usize),
        (Hop::Data { tag, index }, Value::Variant(_, has, fields)) if tag == has => fields.get(*index as usize),
        (Hop::Some, Value::Variant(_, SOME_TAG, fields)) => fields.first(),
        (Hop::Item(i), Value::Tuple(items)) => items.get(*i as usize),
        (Hop::MapValue, Value::Map(m)) => {
            for (k, x) in m.iter() {
                at.push(k.clone());
                records(x, rest, at, out);
                at.pop();
            }
            return;
        }
        _ => None,
    };
    if let Some(v) = next {
        records(v, rest, at, out);
    }
}
