//! The items of one `@given`, put together: each says something of the world the test starts in, and none is overruled
//! without a word.

use spec_lang_diag::Diag;
use spec_lang_engine::machine::answering::Answering;
use spec_lang_engine::world::FlowPlace;
use spec_lang_engine::{Interp, Key, Value, World};
use spec_lang_ir::{DeviceId, HandlerId, ModuleId, Program, StateId};
use spec_lang_syntax::Span;
use spec_lang_world::List;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// What the items so far have settled.
#[derive(Debug, Default)]
pub(crate) struct Stated {
    /// The last item, `None` before the first.
    last: Option<Span>,
    /// Each module that one of them gave, with the last that did.
    modules: BTreeMap<ModuleId, Span>,
    /// Each part of a state that one of them gave: `seats[1]`.
    parts: Vec<(StateId, Vec<Key>, Span)>,
    /// Each device that one of them gave, with the last that did.
    devices: BTreeMap<DeviceId, Span>,
    /// Each register that one of them gave: `Uart.lsr`.
    registers: Vec<(DeviceId, Vec<Key>, Span)>,
    /// The last that set the clock.
    clock: Option<Span>,
    /// The handlers whose pretend the `@given` names itself: no test says anything of these.
    own: BTreeSet<HandlerId>,
    /// Each other handler that one of them told or asked something, with the last that did.
    told: BTreeMap<HandlerId, Span>,
    /// The last that said what is to go wrong.
    faults: Option<Span>,
}

/// Where another test ended.
pub(crate) struct End {
    pub(crate) world: World,
    pub(crate) handlers: Answering,
}

impl Stated {
    pub(crate) fn with(own: BTreeSet<HandlerId>) -> Self {
        Stated { own, ..Stated::default() }
    }

    /// `state -> value`: it stands on top of a test before it.
    pub(crate) fn place(&mut self, prog: &Program, state: StateId, at: Span) {
        self.last = Some(at);
        self.modules.insert(prog.state(state).info.module, at);
    }

    /// `state[key] -> value`: it may say more of what an item before it gave, and not say that anew.
    pub(crate) fn part(&mut self, prog: &Program, state: StateId, keys: Vec<Key>, at: Span) -> Result<(), Diag> {
        let undone = self.parts.iter().find(|(s, k, _)| *s == state && k.starts_with(&keys));
        if let Some((.., first)) = undone {
            return Err(twice(prog, "give one place", *first, at));
        }
        self.parts.push((state, keys, at));
        self.place(prog, state, at);
        Ok(())
    }

    /// `Uart.lsr -> 0x20`: what the device has put into a register, which it can say once.
    pub(crate) fn register(&mut self, prog: &Program, device: DeviceId, keys: Vec<Key>, at: Span) -> Result<(), Diag> {
        if let Some((.., first)) = self.registers.iter().find(|(d, k, _)| *d == device && *k == keys) {
            return Err(twice(prog, "give one register", *first, at));
        }
        self.registers.push((device, keys, at));
        self.devices.insert(device, at);
        self.last = Some(at);
        Ok(())
    }

    /// A call of a test's operation, `clock.at(5s)`, `http.reply(503)`: what the handlers were told `before` and `after` it.
    pub(crate) fn did(
        &mut self,
        prog: &Program,
        before: &Answering,
        after: &Answering,
        sets_the_clock: bool,
        at: Span,
    ) {
        self.last = Some(at);
        let changed = handlers(prog).filter(|h| after.differs(before, *h));
        self.told.extend(changed.map(|h| (h, at)));
        if after.faults != before.faults {
            self.faults = Some(at);
        }
        if sets_the_clock {
            self.clock = Some(at);
        }
    }

    /// Another test, which ended in `end`: it gives every module that it left other than it `began`, whatever happened
    /// on the way, every device that is not as it was or was told something, and the clock when it moved it. What an item before it gave stays, and where both gave one module, or
    /// the clock, they have to agree.
    pub(crate) fn test(
        &mut self,
        it: &mut Interp<'_>,
        End { world: end, handlers }: End,
        began: &Interp<'_>,
        at: Span,
    ) -> Result<(), Diag> {
        let prog = it.prog;
        self.take_over(it, &handlers, &began.answering(), at)?;
        let (world, began) = (&mut it.world, &began.world);
        let mut gives: BTreeMap<ModuleId, Vec<usize>> = BTreeMap::new();
        for (i, s) in prog.states.iter().enumerate() {
            gives.entry(s.info.module).or_default().push(i);
        }
        let moved = end.now != began.now;
        gives.retain(|_, states| states.iter().any(|i| end.states[*i] != began.states[*i]));
        let told =
            |w: &World, d: DeviceId| -> Vec<_> { w.written.iter().filter(|(of, ..)| *of == d).cloned().collect() };
        let mut devices: Vec<DeviceId> = (0..).map(DeviceId).take(prog.devices.len()).collect();
        devices.retain(|d| end.devices[d.index()] != began.devices[d.index()] || !told(&end, *d).is_empty());
        if let Some(before) = self.last.replace(at) {
            for (m, states) in &gives {
                let agree = states.iter().all(|i| end.states[*i] == world.states[*i]);
                if let Some(first) = self.modules.get(m).filter(|_| !agree) {
                    return Err(twice(
                        prog,
                        &format!("leave the module `{}` different", prog.module(*m).name),
                        *first,
                        at,
                    )
                    .with_note("start from a test that does both, or write states after the one test"));
                }
                states.iter().for_each(|i| world.states[*i] = end.states[*i].clone());
            }
            for d in &devices {
                let (registers, writes) = (&end.devices[d.index()], told(&end, *d));
                if *registers == world.devices[d.index()] && writes == told(world, *d) {
                    continue;
                }
                if let Some(first) = self.devices.get(d) {
                    let what = format!("leave the device `{}` different", prog.device(*d).info.name);
                    return Err(twice(prog, &what, *first, at));
                }
                Rc::make_mut(&mut world.devices)[d.index()].clone_from(registers);
                world.written.extend(writes);
            }
            let flight = Rc::make_mut(&mut world.flight);
            // Its records have their variants since then.
            let stands = prog.stands();
            let given = |place: &FlowPlace| {
                let state = stands.get(place.stand as usize).map(|s| s.state.index());
                state.is_some_and(|s| gives.values().flatten().any(|i| *i == s))
            };
            flight.entered.retain(|place, _| !given(place));
            let entered = end.flight.entered.iter().filter(|(place, _)| given(place));
            flight.entered.extend(entered.map(|(place, at)| (place.clone(), *at)));
            if moved && end.now != world.now {
                if let Some(first) = self.clock {
                    return Err(twice(prog, "leave the clock at different times", first, at));
                }
                world.now = end.now;
                flight.timers.clone_from(&end.flight.timers);
            }
            flight.commits = flight.commits.max(end.flight.commits);
            // Two that own equal values own the same ones, as they agree on the states that say so.
            let live = Rc::make_mut(&mut world.live);
            for (ty, theirs) in end.live.iter() {
                let ours = live.entry(*ty).or_default();
                for v in theirs {
                    let times = |xs: &List<Value>| xs.iter().filter(|x| *x == v).count();
                    if times(ours) < times(theirs) {
                        ours.insert(ours.partition_point(|x| x <= v), v.clone());
                    }
                }
            }
            // The replies a rule has kept go with what its calls did.
            for (key, kept) in end.flight.replies.iter() {
                let rule = &prog.rule(key.0).info;
                match flight.replies.get(key) {
                    None => drop(flight.replies.insert(key.clone(), kept.clone())),
                    Some(first) if first == kept => {}
                    Some(_) => {
                        let what = format!("have another reply of `{}` for one key", prog.qualified(rule));
                        return Err(twice(prog, &what, before, at));
                    }
                }
            }
        } else {
            *world = end;
        }
        if moved {
            self.clock = Some(at);
        }
        self.modules.extend(gives.into_keys().map(|m| (m, at)));
        self.devices.extend(devices.into_iter().map(|d| (d, at)));
        Ok(())
    }

    /// What the handlers were told there goes on, but for those whose pretend this `@given` names.
    fn take_over(&mut self, it: &mut Interp<'_>, end: &Answering, began: &Answering, at: Span) -> Result<(), Diag> {
        let (prog, stands) = (it.prog, it.answering());
        for h in handlers(prog).filter(|h| !self.own.contains(h) && end.differs(began, *h)) {
            if let Some(first) = self.told.get(&h).filter(|_| stands.differs(began, h) && end.differs(&stands, h)) {
                let name = &prog.handler(h).info.name;
                let is_another = end.installs_another(&stands, h);
                let what = if is_another {
                    format!("run another pretend for `{name}`")
                } else {
                    format!("leave the handler `{name}` different")
                };
                return Err(twice(prog, &what, *first, at)
                    .with_note("name the pretend that runs here in this `@given`: it begins anew then"));
            }
            it.takes_over(end, h);
            self.told.insert(h, at);
        }
        if end.faults != began.faults {
            if let Some(first) = self.faults.filter(|_| stands.faults != began.faults && end.faults != stands.faults) {
                return Err(twice(prog, "let other calls go wrong", first, at));
            }
            it.machine.faults = end.faults;
            self.faults = Some(at);
        }
        Ok(())
    }
}

/// The handlers of the program.
fn handlers(prog: &Program) -> impl Iterator<Item = HandlerId> {
    (0..).map(HandlerId).take(prog.handlers.len())
}

/// Two items do `what`, and nothing says which is meant.
pub(crate) fn twice(prog: &Program, what: &str, first: Span, second: Span) -> Diag {
    let (first, then) = (prog.snippet(first), prog.snippet(second));
    Diag::error("E-WORLD", second, format!("`{first}` and `{then}` {what}"))
}
