//! Rows that not every caller may change or see: `@access(owner -> all)` on a state (`docs/idea/27-authorization.md`).

use super::RefusedBy;
use crate::error::{Halt, Halted};
use crate::eval::{Env, Key};
use crate::interp::Interp;
use crate::value::Value;
use spec_lang_ir::*;
use std::collections::BTreeMap;
use std::rc::Rc;

type Map = BTreeMap<Value, Value>;

impl<'p> Interp<'p> {
    /// Before a write at `place`, of `value` or of an operation that takes `last`: the caller may do that with each row
    /// that it writes. One that they may not write is `Missing`, as if it were not there. A row that the place or the
    /// operation names is written whatever it holds; when all of the state is, those are that will differ.
    pub(crate) fn may_write(
        &mut self,
        place: &Place,
        keys: &[Key],
        value: Option<&Value>,
        last: Option<&Value>,
    ) -> Halted<()> {
        let PlaceRoot::State(state) = place.root else { return Ok(()) };
        if self.machine.caller.is_none() || self.prog.state(state).access.is_empty() {
            return Ok(());
        }
        let Some(Value::Map(rows)) = self.world.states.get(state.index()).cloned() else { return Ok(()) };
        let written: Vec<(RowOp, Value)> = match (keys, value) {
            ([Key::Index(k), inside @ ..], _) => match (rows.get(k), value) {
                (Some(row), _) => vec![(RowOp::Update, row.clone())],
                (None, Some(new)) if inside.is_empty() => vec![(RowOp::Create, new.clone())],
                // There is no such row, and the write says so.
                _ => Vec::new(),
            },
            (_, Some(Value::Map(new))) => differences(&rows, new),
            _ => last.and_then(|k| rows.get(k)).map(|row| (RowOp::Remove, row.clone())).into_iter().collect(),
        };
        let Some(by) = self.machine.caller.clone() else { return Ok(()) };
        for (op, row) in written {
            if !self.may(state, &by, &row, |ops| ops.allows(op))? {
                return Err(self.refused(Halt::fail("Missing"), RefusedBy::Row { state, op }));
            }
        }
        Ok(())
    }

    /// Whether some clause lets `by` do this with a row of `s`. A subject that fails is one that says no.
    fn may(&mut self, s: StateId, by: &Value, row: &Value, does: impl Fn(RowOps) -> bool) -> Halted<bool> {
        for g in self.prog.state(s).access.iter().filter(|g| does(g.ops)) {
            let yes = match g.who {
                Who::Field(i) => matches!(row, Value::Record(_, fields) if fields.get(i as usize) == Some(by)),
                Who::Subject(who) => {
                    let args = [Some(by.clone())].into_iter().chain(who.takes_row.then(|| Some(row.clone())));
                    match self.call_fn(who.f, &[], args.collect()) {
                        Ok(v) => v == Value::Bool(true),
                        Err(Halt::Fail(_)) => false,
                        Err(h) => return Err(h),
                    }
                }
            };
            self.went(g.span, &Value::Bool(yes));
            if yes {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// `run`, the answer of `f`, a `fn` with an `@access`: who calls may, and of each state it sees the rows that they may
    /// read. One that asks another gets what everybody gets from it: who that is asked for sees what they may.
    pub(crate) fn query<T>(
        &mut self,
        env: &mut Env,
        f: FnId,
        run: impl FnOnce(&mut Self, &mut Env) -> Halted<T>,
    ) -> Halted<T> {
        let mut outer = std::mem::take(&mut self.machine.whole);
        self.exchange(&mut outer);
        let gave = self.access(env, DeclRef::Fn(f), &self.prog.func(f).access);
        let gave = gave.and_then(|()| self.seen(env, f)).and_then(|mut seen| {
            self.exchange(&mut seen);
            self.machine.whole = seen;
            let gave = run(self, env);
            let mut seen = std::mem::take(&mut self.machine.whole);
            self.exchange(&mut seen);
            gave
        });
        self.exchange(&mut outer);
        self.machine.whole = outer;
        gave
    }

    /// Of each state that `f` reads and that is not for everybody, the rows that its caller may read.
    fn seen(&mut self, env: &Env, f: FnId) -> Halted<Vec<(StateId, Value)>> {
        let (Some(by), Some(states)) =
            (self.caller.and_then(|by| env.get(by).cloned()), self.queries.clone().get(&f).cloned())
        else {
            return Ok(Vec::new());
        };
        let mut out = Vec::new();
        for s in states {
            let Some(Value::Map(all)) = self.world.states.get(s.index()).cloned() else { continue };
            let mut seen = Map::new();
            for (key, row) in all.iter() {
                if self.may(s, &by, row, |ops| ops.read)? {
                    seen.insert(key.clone(), row.clone());
                }
            }
            out.push((s, Value::Map(Rc::new(seen))));
        }
        Ok(out)
    }

    /// Each of these states has the value beside it, and that is the one it had.
    fn exchange(&mut self, states: &mut [(StateId, Value)]) {
        for (s, v) in states {
            if let Some(at) = self.world.states.get_mut(s.index()) {
                std::mem::swap(at, v);
            }
        }
    }
}

/// What a write of `new` over `old` does to the rows that differ: one that goes and one that changes as it was, one that
/// appears as it is.
fn differences(old: &Map, new: &Map) -> Vec<(RowOp, Value)> {
    let was = old.iter().filter_map(|(k, row)| match new.get(k) {
        None => Some((RowOp::Remove, row.clone())),
        Some(now) => (now != row).then(|| (RowOp::Update, row.clone())),
    });
    let appear = new.iter().filter(|(k, _)| !old.contains_key(k)).map(|(_, row)| (RowOp::Create, row.clone()));
    was.chain(appear).collect()
}
