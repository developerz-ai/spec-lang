//! The world, the machine, each handler operation, events and replies of traces.

use crate::rt::{self, Failure, Int, Opt, R, Show};
use crate::rt::draw::Seen;
use crate::rt::program::{Check, LawDecl, Program, TestDecl};
use crate::seen::Typed;

/// Every state's value at one moment.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct World {
    /// `drone.pilot.Pilot.kept_m`
    pub pilot_kept_m: crate::drone::pilot::Memory,
}

impl Show for World {
    fn show(&self) -> String {
        rt::show::seq(
            "World(",
            [format!("drone.pilot.Pilot.kept_m: {}", self.pilot_kept_m.show())]
                .into_iter(),
            ")",
        )
    }
}

/// The state of `PretendOut`, what tests run for `out`.
#[derive(Clone, Debug, PartialEq)]
pub struct PretendOut {
    pub sent: Vec<String>,
}

/// Every handler's pretend state.
#[derive(Clone, Debug)]
pub struct Handlers {
    pub out: PretendOut,
}

/// One run of the program: the world and the handlers' state, with what an open step puts back.
#[derive(Clone, Debug)]
pub struct Machine {
    pub world: World,
    pub handlers: Handlers,
    /// What they began with, for a run that goes on from this one.
    pub begins: Handlers,
    log: rt::undo::Log<Undo>,
}

/// What puts one write back: the keys that lead to its place, and what was there.
#[derive(Clone, Debug)]
pub enum Undo {
    SetPilotKeptM(crate::drone::pilot::Memory),
    PushOutSent,
}

impl Machine {
    /// `drone.pilot.Pilot.kept_m = value`
    pub fn set_pilot_kept_m(&mut self, value: crate::drone::pilot::Memory) {
        let old = std::mem::replace(&mut self.world.pilot_kept_m, value);
        self.log.push(Undo::SetPilotKeptM(old));
    }
    /// `out.sent.push(value)`
    pub fn push_out_sent(&mut self, value: String) {
        self.handlers.out.sent.push(value);
        self.log.push(Undo::PushOutSent);
    }
}

impl Program for Machine {
    type World = World;
    type Event = Event;
    type Out = Out;
    type Typed = Typed;
    type Thing = ();
    type Undo = Undo;
    fn start() -> R<Machine> {
        let pilot_kept_m = crate::drone::pilot::Memory::new(None, None, None, None)?;
        let begins = Handlers {
            out: PretendOut {
                sent: Vec::<String>::new(),
            },
        };
        Ok(Machine {
            world: World { pilot_kept_m },
            handlers: begins.clone(),
            begins,
            log: rt::undo::Log::default(),
        })
    }
    fn world(&self) -> &World {
        &self.world
    }
    fn set_world(&mut self, world: World) {
        self.world = world;
    }
    fn undo_log(&mut self) -> &mut rt::undo::Log<Undo> {
        &mut self.log
    }
    fn put_back(&mut self, undo: Undo) -> R<()> {
        match undo {
            Undo::SetPilotKeptM(old) => {
                self.world.pilot_kept_m = old;
            }
            Undo::PushOutSent => {
                self.handlers.out.sent.pop();
            }
        }
        Ok(())
    }
    fn digest_world(world: &World) {
        rt::digest::value("drone.pilot.Pilot.kept_m", &world.pilot_kept_m);
    }
    fn tests() -> &'static [TestDecl<Machine>] {
        crate::checks::TESTS
    }
    fn laws() -> &'static [LawDecl<Machine>] {
        crate::checks::LAWS
    }
    fn checks() -> &'static [Check<Machine>] {
        crate::checks::CHECKS
    }
    fn see_world(world: &World, seen: &mut Seen<Typed>) {
        crate::seen::world(world, seen);
    }
    fn see_event(event: &Event, seen: &mut Seen<Typed>) {
        crate::seen::event(event, seen);
    }
    fn random_world(&mut self, _draw: &mut Draw<'_>, _whole: bool) -> R<World> {
        Err(rt::stop("E-GEN", "no law draws a world"))
    }
    fn random_event(&mut self, _draw: &mut Draw<'_>, _rule: usize) -> R<Event> {
        Err(rt::stop("E-GEN", "no law draws a call"))
    }
    fn rule_of(event: &Event) -> usize {
        match event {
            Event::Fly { .. } => 0,
            Event::PilotKeepM { .. } => 1,
            Event::PilotDone { .. } => 2,
            Event::PilotSample { .. } => 3,
        }
    }
    fn call(&mut self, event: &Event) -> R<Result<Out, Failure>> {
        Ok(
            match event {
                Event::Fly { points, wind } => {
                    rt::settle(crate::drone::log::fly(self, points, Some(wind.clone())))?
                        .map(Out::Unit)
                }
                Event::PilotKeepM { next } => {
                    rt::settle(crate::drone::pilot::pilot_keep_m_ends(self, next))?
                        .map(Out::Unit)
                }
                Event::PilotDone { answer } => {
                    rt::settle(crate::drone::pilot::pilot_done_ends(self, answer))?
                        .map(Out::TupleMotorsMemory)
                }
                Event::PilotSample { plan, seen } => {
                    rt::settle(crate::drone::pilot::pilot_sample_ends(self, plan, seen))?
                        .map(Out::TupleMotorsMemory)
                }
            },
        )
    }
    fn take_over(&mut self, end: &Machine, began: &Machine, own: &[usize]) -> bool {
        let mut agree = true;
        if !own.contains(&0) {
            let mut left = end.handlers.out.clone();
            left.sent.clone_from(&end.begins.out.sent);
            agree
                &= rt::program::takes(
                    &mut self.handlers.out,
                    &left,
                    &began.handlers.out,
                );
            if self.handlers.out == left {
                self.begins.out.clone_from(&end.begins.out);
            }
        }
        agree
    }
}

/// `out.line` of library `cli`: in checks, its pretend runs.
pub fn out_line(m: &mut Machine, text: String) -> R<()> {
    m.push_out_sent(text.clone());
    Ok(())
}

/// `out.text` of library `cli`: in checks, its pretend runs.
pub fn out_text(m: &mut Machine) -> R<String> {
    let sent = m.handlers.out.sent.clone();
    Ok(
        rt::list::map(&sent, |line: &String| -> R<String> { Ok(format!("{}\n", line)) })?
            .join(""),
    )
}

/// A call of a rule with its arguments, as a trace records it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Event {
    /// `drone.log.fly`
    Fly { points: String, wind: Opt<Int> },
    /// `drone.pilot.Pilot.keep_m`
    PilotKeepM { next: crate::drone::pilot::Memory },
    /// `drone.pilot.Pilot.done`
    PilotDone { answer: (crate::drone::body::Motors, crate::drone::pilot::Memory) },
    /// `drone.pilot.Pilot.sample`
    PilotSample {
        plan: Vec<crate::drone::pilot::Point>,
        seen: Opt<crate::drone::pilot::Reading>,
    },
}

impl Show for Event {
    fn show(&self) -> String {
        match self {
            Event::Fly { points, wind } => {
                rt::show::seq(
                    "log.fly(",
                    [points.show(), format!("wind: {}", wind.show())].into_iter(),
                    ")",
                )
            }
            Event::PilotKeepM { next } => {
                rt::show::seq("pilot.Pilot.keep_m(", [next.show()].into_iter(), ")")
            }
            Event::PilotDone { answer } => {
                rt::show::seq("pilot.Pilot.done(", [answer.show()].into_iter(), ")")
            }
            Event::PilotSample { plan, seen } => {
                rt::show::seq(
                    "pilot.Pilot.sample(",
                    [plan.show(), format!("seen: {}", seen.show())].into_iter(),
                    ")",
                )
            }
        }
    }
}

/// What a rule gives, one variant per result type.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Out {
    Unit(()),
    TupleMotorsMemory((crate::drone::body::Motors, crate::drone::pilot::Memory)),
}

impl Show for Out {
    fn show(&self) -> String {
        match self {
            Out::Unit(v) => v.show(),
            Out::TupleMotorsMemory(v) => v.show(),
        }
    }
}

/// A step's reply: the rule's value or its refusal.
pub type Reply = rt::trace::Reply<Out>;

/// The world at a moment of a trace.
pub type Moment = rt::trace::Moment<World>;

/// One step of a trace: the call, its reply, the world before and after.
pub type Step = rt::trace::Step<Event, Out, World>;

/// What a law reads.
pub type Trace = rt::trace::Trace<Event, Out, World>;

/// The draws of one call, one start world, one run or one set of a law's parameters.
pub type Draw<'a> = rt::draw::Draw<'a, Machine>;
