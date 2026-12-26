//! The world, the machine, each handler operation, events and replies of traces.

use crate::rt::{self, Failure, Int, R, Show};
use crate::rt::draw::Seen;
use crate::rt::program::{Check, LawDecl, Program, TestDecl};
use crate::seen::Typed;

/// Every state's value at one moment.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct World {
    /// `raft.cluster.world`
    pub world: crate::raft::cluster::World,
    /// `raft.cluster.seen`
    pub seen: String,
    /// `raft.node.me`
    pub me: Int,
    /// `raft.node.here`
    pub here: crate::raft::model::Server,
}

impl Show for World {
    fn show(&self) -> String {
        rt::show::seq(
            "World(",
            [
                format!("raft.cluster.world: {}", self.world.show()),
                format!("raft.cluster.seen: {}", self.seen.show()),
                format!("raft.node.me: {}", self.me.show()),
                format!("raft.node.here: {}", self.here.show()),
            ]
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
    SetWorld(crate::raft::cluster::World),
    SetSeen(String),
    SetHere(crate::raft::model::Server),
    SetMe(Int),
    PushOutSent,
}

impl Machine {
    /// `raft.cluster.world = value`
    pub fn set_world(&mut self, value: crate::raft::cluster::World) {
        let old = std::mem::replace(&mut self.world.world, value);
        self.log.push(Undo::SetWorld(old));
    }
    /// `raft.cluster.seen = value`
    pub fn set_seen(&mut self, value: String) {
        let old = std::mem::replace(&mut self.world.seen, value);
        self.log.push(Undo::SetSeen(old));
    }
    /// `raft.node.here = value`
    pub fn set_here(&mut self, value: crate::raft::model::Server) {
        let old = std::mem::replace(&mut self.world.here, value);
        self.log.push(Undo::SetHere(old));
    }
    /// `raft.node.me = value`
    pub fn set_me(&mut self, value: Int) {
        let old = std::mem::replace(&mut self.world.me, value);
        self.log.push(Undo::SetMe(old));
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
        let world = crate::raft::cluster::start()?.to_owned();
        let seen = crate::raft::cluster::start()?.show();
        let me = 1;
        let here = crate::raft::server::fresh(crate::raft::server::founders()?)?;
        rt::claim(crate::conform::server_no(&me)?, "the initial value of raft.node.me")?;
        let begins = Handlers {
            out: PretendOut {
                sent: Vec::<String>::new(),
            },
        };
        Ok(Machine {
            world: World { world, seen, me, here },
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
            Undo::SetWorld(old) => {
                self.world.world = old;
            }
            Undo::SetSeen(old) => {
                self.world.seen = old;
            }
            Undo::SetHere(old) => {
                self.world.here = old;
            }
            Undo::SetMe(old) => {
                self.world.me = old;
            }
            Undo::PushOutSent => {
                self.handlers.out.sent.pop();
            }
        }
        Ok(())
    }
    fn digest_world(world: &World) {
        rt::digest::value("raft.cluster.world", &world.world);
        rt::digest::value("raft.cluster.seen", &world.seen);
        rt::digest::value("raft.node.me", &world.me);
        rt::digest::value("raft.node.here", &world.here);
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
    fn random_world(&mut self, draw: &mut Draw<'_>, whole: bool) -> R<World> {
        let m = self;
        Ok(World {
            world: if !whole && draw.keeps() {
                m.world.world.clone()
            } else {
                crate::draw::world(m, draw)?
            },
            seen: if !whole && draw.keeps() {
                m.world.seen.clone()
            } else {
                crate::draw::text(m, draw)?
            },
            me: if !whole && draw.keeps() {
                m.world.me
            } else {
                crate::draw::server_no(m, draw)?
            },
            here: if !whole && draw.keeps() {
                m.world.here.clone()
            } else {
                crate::draw::server(m, draw)?
            },
        })
    }
    fn random_event(&mut self, draw: &mut Draw<'_>, rule: usize) -> R<Event> {
        let m = self;
        match rule {
            0 => {
                Ok(Event::Happens {
                    what: crate::draw::r#move(m, draw)?,
                    arrivals: crate::draw::arrivals(m, draw)?,
                })
            }
            _ => Err(rt::stop("E-GEN", "no law draws a call of this rule")),
        }
    }
    fn rule_of(event: &Event) -> usize {
        match event {
            Event::Happens { .. } => 0,
            Event::Done { .. } => 1,
            Event::Start { .. } => 2,
            Event::TimeOut { .. } => 3,
            Event::Beat { .. } => 4,
            Event::Hear { .. } => 5,
            Event::Ask { .. } => 6,
            Event::Change { .. } => 7,
            Event::Show_ { .. } => 8,
        }
    }
    fn call(&mut self, event: &Event) -> R<Result<Out, Failure>> {
        Ok(
            match event {
                Event::Happens { what, arrivals } => {
                    rt::settle(crate::raft::cluster::happens(self, what, arrivals))?
                        .map(Out::ListMessage)
                }
                Event::Done { turn } => {
                    rt::settle(crate::raft::node::done(self, turn))?.map(Out::Unit)
                }
                Event::Start { no } => {
                    rt::settle(crate::raft::node::start(self, *no))?.map(Out::Unit)
                }
                Event::TimeOut {} => {
                    rt::settle(crate::raft::node::time_out(self))?.map(Out::Unit)
                }
                Event::Beat {} => {
                    rt::settle(crate::raft::node::beat(self))?.map(Out::Unit)
                }
                Event::Hear { line } => {
                    rt::settle(crate::raft::node::hear(self, line))?.map(Out::Unit)
                }
                Event::Ask { value } => {
                    rt::settle(crate::raft::node::ask(self, *value))?.map(Out::Unit)
                }
                Event::Change { who } => {
                    rt::settle(crate::raft::node::change(self, *who))?.map(Out::Unit)
                }
                Event::Show_ {} => {
                    rt::settle(crate::raft::node::show(self))?.map(Out::Unit)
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
    /// `raft.cluster.happens`
    Happens { what: crate::raft::cluster::Move, arrivals: Vec<Int> },
    /// `raft.node.done`
    Done { turn: crate::raft::server::Turn },
    /// `raft.node.start`
    Start { no: Int },
    /// `raft.node.time_out`
    TimeOut {},
    /// `raft.node.beat`
    Beat {},
    /// `raft.node.hear`
    Hear { line: String },
    /// `raft.node.ask`
    Ask { value: Int },
    /// `raft.node.change`
    Change { who: Int },
    /// `raft.node.show`
    Show_ {},
}

impl Show for Event {
    fn show(&self) -> String {
        match self {
            Event::Happens { what, arrivals } => {
                rt::show::seq(
                    "cluster.happens(",
                    [what.show(), format!("arrivals: {}", arrivals.show())].into_iter(),
                    ")",
                )
            }
            Event::Done { turn } => {
                rt::show::seq("node.done(", [turn.show()].into_iter(), ")")
            }
            Event::Start { no } => {
                rt::show::seq("node.start(", [no.show()].into_iter(), ")")
            }
            Event::TimeOut {} => rt::show::seq("node.time_out(", [].into_iter(), ")"),
            Event::Beat {} => rt::show::seq("node.beat(", [].into_iter(), ")"),
            Event::Hear { line } => {
                rt::show::seq("node.hear(", [line.show()].into_iter(), ")")
            }
            Event::Ask { value } => {
                rt::show::seq("node.ask(", [value.show()].into_iter(), ")")
            }
            Event::Change { who } => {
                rt::show::seq("node.change(", [who.show()].into_iter(), ")")
            }
            Event::Show_ {} => rt::show::seq("node.show(", [].into_iter(), ")"),
        }
    }
}

/// What a rule gives, one variant per result type.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Out {
    Unit(()),
    ListMessage(Vec<crate::raft::model::Message>),
}

impl Show for Out {
    fn show(&self) -> String {
        match self {
            Out::Unit(v) => v.show(),
            Out::ListMessage(v) => v.show(),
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
