//! The world, the machine, each handler operation, events and replies of traces.

use crate::rt::{self, Failure, Int, Opt, R, Show};
use crate::rt::draw::Seen;
use crate::rt::program::{Check, LawDecl, Program, TestDecl};
use crate::seen::Typed;
use std::collections::BTreeMap;

/// Every state's value at one moment.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct World {
    /// `together.page.table`
    pub table: crate::together::page::Table,
    /// `together.room.desks`
    pub desks: BTreeMap<Int, crate::together::desk::Desk>,
    /// `together.room.sent`
    pub sent: Vec<crate::together::model::Change>,
    /// `together.terminal.mine`
    pub mine: Opt<crate::together::desk::Desk>,
    /// `together.terminal.log`
    pub log: Vec<crate::together::model::Change>,
}

impl Show for World {
    fn show(&self) -> String {
        rt::show::seq(
            "World(",
            [
                format!("together.page.table: {}", self.table.show()),
                format!("together.room.desks: {}", self.desks.show()),
                format!("together.room.sent: {}", self.sent.show()),
                format!("together.terminal.mine: {}", self.mine.show()),
                format!("together.terminal.log: {}", self.log.show()),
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
    SetTable(Box<crate::together::page::Table>),
    SetDesksAt(Int, Box<Option<crate::together::desk::Desk>>),
    PushSent,
    SetMine(Box<Opt<crate::together::desk::Desk>>),
    PushLog,
    PushOutSent,
}

impl Machine {
    /// `together.page.table = value`
    pub fn set_table(&mut self, value: crate::together::page::Table) {
        let old = std::mem::replace(&mut self.world.table, value);
        self.log.push(Undo::SetTable(Box::new(old)));
    }
    /// `together.room.desks[..] = value`
    pub fn set_desks_at(&mut self, k0: Int, value: crate::together::desk::Desk) {
        let old = self.world.desks.insert(k0, value);
        self.log.push(Undo::SetDesksAt(k0, Box::new(old)));
    }
    /// `together.room.sent.push(value)`
    pub fn push_sent(&mut self, value: crate::together::model::Change) {
        self.world.sent.push(value);
        self.log.push(Undo::PushSent);
    }
    /// `together.terminal.mine = value`
    pub fn set_mine(&mut self, value: Opt<crate::together::desk::Desk>) {
        let old = std::mem::replace(&mut self.world.mine, value);
        self.log.push(Undo::SetMine(Box::new(old)));
    }
    /// `together.terminal.log.push(value)`
    pub fn push_log(&mut self, value: crate::together::model::Change) {
        self.world.log.push(value);
        self.log.push(Undo::PushLog);
    }
    /// `out.sent.push(value)`
    pub fn push_out_sent(&mut self, value: String) {
        self.handlers.out.sent.push(value);
        self.log.push(Undo::PushOutSent);
    }
}

/// What a call of a rule is about: a value by which a state is kept.
#[derive(Clone, Debug, PartialEq)]
pub enum Thing {
    Of0(Int),
}

impl Program for Machine {
    type World = World;
    type Event = Event;
    type Out = Out;
    type Typed = Typed;
    type Thing = Thing;
    type Undo = Undo;
    fn start() -> R<Machine> {
        let table = crate::together::page::Table::new(None, None, None)?;
        let desks = BTreeMap::new();
        let sent = Vec::new();
        let mine = Opt::None;
        let log = Vec::new();
        rt::claim(
            crate::conform::map_seat_desk(&desks)?,
            "the initial value of together.room.desks",
        )?;
        let begins = Handlers {
            out: PretendOut {
                sent: Vec::<String>::new(),
            },
        };
        Ok(Machine {
            world: World {
                table,
                desks,
                sent,
                mine,
                log,
            },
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
            Undo::SetTable(old) => {
                let old = *old;
                self.world.table = old;
            }
            Undo::SetDesksAt(k0, old) => {
                let old = *old;
                rt::undo::entry(&mut self.world.desks, k0, old);
            }
            Undo::PushSent => {
                self.world.sent.pop();
            }
            Undo::SetMine(old) => {
                let old = *old;
                self.world.mine = old;
            }
            Undo::PushLog => {
                self.world.log.pop();
            }
            Undo::PushOutSent => {
                self.handlers.out.sent.pop();
            }
        }
        Ok(())
    }
    fn digest_world(world: &World) {
        rt::digest::value("together.page.table", &world.table);
        rt::digest::value("together.room.desks", &world.desks);
        rt::digest::value("together.room.sent", &world.sent);
        rt::digest::value("together.terminal.mine", &world.mine);
        rt::digest::value("together.terminal.log", &world.log);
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
            table: if !whole && draw.keeps() {
                m.world.table.clone()
            } else {
                crate::draw::table(m, draw)?
            },
            desks: if !whole && draw.keeps() {
                m.world.desks.clone()
            } else {
                crate::draw::map_seat_desk(m, draw)?
            },
            sent: if !whole && draw.keeps() {
                m.world.sent.clone()
            } else {
                crate::draw::list_change(m, draw)?
            },
            mine: if !whole && draw.keeps() {
                m.world.mine.clone()
            } else {
                crate::draw::option_desk(m, draw)?
            },
            log: if !whole && draw.keeps() {
                m.world.log.clone()
            } else {
                crate::draw::list_change(m, draw)?
            },
        })
    }
    fn random_event(&mut self, draw: &mut Draw<'_>, rule: usize) -> R<Event> {
        let m = self;
        match rule {
            5 => {
                draw.looks(&m.world);
                Ok(Event::TogetherRoomEdit {
                    who: match draw.about(0) {
                        Some(Thing::Of0(v)) => v,
                        _ => crate::draw::seat(m, draw)?,
                    },
                    at: crate::draw::place(m, draw)?,
                    cut: crate::draw::cut(m, draw)?,
                    add: crate::draw::few(m, draw)?,
                })
            }
            6 => {
                draw.looks(&m.world);
                Ok(Event::TogetherRoomUndo {
                    who: match draw.about(0) {
                        Some(Thing::Of0(v)) => v,
                        _ => crate::draw::seat(m, draw)?,
                    },
                })
            }
            7 => {
                draw.looks(&m.world);
                Ok(Event::TogetherRoomRedo {
                    who: match draw.about(0) {
                        Some(Thing::Of0(v)) => v,
                        _ => crate::draw::seat(m, draw)?,
                    },
                })
            }
            8 => {
                draw.looks(&m.world);
                Ok(Event::Bring {
                    to: match draw.about(0) {
                        Some(Thing::Of0(v)) => v,
                        _ => crate::draw::seat(m, draw)?,
                    },
                    nth: crate::draw::place(m, draw)?,
                })
            }
            9 => {
                draw.looks(&m.world);
                Ok(Event::BringAgain {
                    to: match draw.about(0) {
                        Some(Thing::Of0(v)) => v,
                        _ => crate::draw::seat(m, draw)?,
                    },
                    nth: crate::draw::place(m, draw)?,
                })
            }
            10 => {
                draw.looks(&m.world);
                Ok(Event::BringAll {
                    to: match draw.about(0) {
                        Some(Thing::Of0(v)) => v,
                        _ => crate::draw::seat(m, draw)?,
                    },
                })
            }
            _ => Err(rt::stop("E-GEN", "no law draws a call of this rule")),
        }
    }
    fn rule_of(event: &Event) -> usize {
        match event {
            Event::Typed { .. } => 0,
            Event::Pointed { .. } => 1,
            Event::TogetherPageUndo { .. } => 2,
            Event::TogetherPageRedo { .. } => 3,
            Event::Flip { .. } => 4,
            Event::TogetherRoomEdit { .. } => 5,
            Event::TogetherRoomUndo { .. } => 6,
            Event::TogetherRoomRedo { .. } => 7,
            Event::Bring { .. } => 8,
            Event::BringAgain { .. } => 9,
            Event::BringAll { .. } => 10,
            Event::Open { .. } => 11,
            Event::TogetherTerminalEdit { .. } => 12,
            Event::TogetherTerminalUndo { .. } => 13,
            Event::TogetherTerminalRedo { .. } => 14,
            Event::Hear { .. } => 15,
            Event::Say { .. } => 16,
            Event::Show_ { .. } => 17,
            Event::Play { .. } => 18,
        }
    }
    fn call(&mut self, event: &Event) -> R<Result<Out, Failure>> {
        Ok(
            match event {
                Event::Typed { side, now, caret } => {
                    rt::settle(crate::together::page::typed(self, *side, now, *caret))?
                        .map(Out::Unit)
                }
                Event::Pointed { side, at } => {
                    rt::settle(crate::together::page::pointed(self, *side, *at))?
                        .map(Out::Unit)
                }
                Event::TogetherPageUndo { side } => {
                    rt::settle(crate::together::page::undo(self, *side))?.map(Out::Unit)
                }
                Event::TogetherPageRedo { side } => {
                    rt::settle(crate::together::page::redo(self, *side))?.map(Out::Unit)
                }
                Event::Flip {} => {
                    rt::settle(crate::together::page::flip(self))?.map(Out::Unit)
                }
                Event::TogetherRoomEdit { who, at, cut, add } => {
                    rt::settle(crate::together::room::edit(self, *who, *at, *cut, add))?
                        .map(Out::Unit)
                }
                Event::TogetherRoomUndo { who } => {
                    rt::settle(crate::together::room::undo(self, *who))?.map(Out::Unit)
                }
                Event::TogetherRoomRedo { who } => {
                    rt::settle(crate::together::room::redo(self, *who))?.map(Out::Unit)
                }
                Event::Bring { to, nth } => {
                    rt::settle(crate::together::room::bring(self, *to, *nth))?
                        .map(Out::Unit)
                }
                Event::BringAgain { to, nth } => {
                    rt::settle(crate::together::room::bring_again(self, *to, *nth))?
                        .map(Out::Unit)
                }
                Event::BringAll { to } => {
                    rt::settle(crate::together::room::bring_all(self, *to))?
                        .map(Out::Unit)
                }
                Event::Open { site } => {
                    rt::settle(crate::together::terminal::open(self, *site))?
                        .map(Out::Unit)
                }
                Event::TogetherTerminalEdit { at, cut, add } => {
                    rt::settle(crate::together::terminal::edit(self, *at, *cut, add))?
                        .map(Out::Unit)
                }
                Event::TogetherTerminalUndo {} => {
                    rt::settle(crate::together::terminal::undo(self))?.map(Out::Unit)
                }
                Event::TogetherTerminalRedo {} => {
                    rt::settle(crate::together::terminal::redo(self))?.map(Out::Unit)
                }
                Event::Hear { lines } => {
                    rt::settle(crate::together::terminal::hear(self, lines))?
                        .map(Out::Unit)
                }
                Event::Say {} => {
                    rt::settle(crate::together::terminal::say(self))?.map(Out::Unit)
                }
                Event::Show_ {} => {
                    rt::settle(crate::together::terminal::show(self))?.map(Out::Unit)
                }
                Event::Play { told } => {
                    rt::settle(crate::together::terminal::play(self, told))?
                        .map(Out::Unit)
                }
            },
        )
    }
    fn things(world: &World, kind: usize) -> Vec<Thing> {
        match kind {
            0 => world.desks.keys().cloned().map(Thing::Of0).collect(),
            _ => Vec::new(),
        }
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
    /// `together.page.typed`
    Typed { side: Int, now: String, caret: Int },
    /// `together.page.pointed`
    Pointed { side: Int, at: Int },
    /// `together.page.undo`
    TogetherPageUndo { side: Int },
    /// `together.page.redo`
    TogetherPageRedo { side: Int },
    /// `together.page.flip`
    Flip {},
    /// `together.room.edit`
    TogetherRoomEdit { who: Int, at: Int, cut: Int, add: String },
    /// `together.room.undo`
    TogetherRoomUndo { who: Int },
    /// `together.room.redo`
    TogetherRoomRedo { who: Int },
    /// `together.room.bring`
    Bring { to: Int, nth: Int },
    /// `together.room.bring_again`
    BringAgain { to: Int, nth: Int },
    /// `together.room.bring_all`
    BringAll { to: Int },
    /// `together.terminal.open`
    Open { site: Int },
    /// `together.terminal.edit`
    TogetherTerminalEdit { at: Int, cut: Int, add: String },
    /// `together.terminal.undo`
    TogetherTerminalUndo {},
    /// `together.terminal.redo`
    TogetherTerminalRedo {},
    /// `together.terminal.hear`
    Hear { lines: String },
    /// `together.terminal.say`
    Say {},
    /// `together.terminal.show`
    Show_ {},
    /// `together.terminal.play`
    Play { told: String },
}

impl Show for Event {
    fn show(&self) -> String {
        match self {
            Event::Typed { side, now, caret } => {
                rt::show::seq(
                    "page.typed(",
                    [
                        side.show(),
                        format!("now: {}", now.show()),
                        format!("caret: {}", caret.show()),
                    ]
                        .into_iter(),
                    ")",
                )
            }
            Event::Pointed { side, at } => {
                rt::show::seq(
                    "page.pointed(",
                    [side.show(), format!("at: {}", at.show())].into_iter(),
                    ")",
                )
            }
            Event::TogetherPageUndo { side } => {
                rt::show::seq("page.undo(", [side.show()].into_iter(), ")")
            }
            Event::TogetherPageRedo { side } => {
                rt::show::seq("page.redo(", [side.show()].into_iter(), ")")
            }
            Event::Flip {} => rt::show::seq("page.flip(", [].into_iter(), ")"),
            Event::TogetherRoomEdit { who, at, cut, add } => {
                rt::show::seq(
                    "room.edit(",
                    [
                        who.show(),
                        format!("at: {}", at.show()),
                        format!("cut: {}", cut.show()),
                        format!("add: {}", add.show()),
                    ]
                        .into_iter(),
                    ")",
                )
            }
            Event::TogetherRoomUndo { who } => {
                rt::show::seq("room.undo(", [who.show()].into_iter(), ")")
            }
            Event::TogetherRoomRedo { who } => {
                rt::show::seq("room.redo(", [who.show()].into_iter(), ")")
            }
            Event::Bring { to, nth } => {
                rt::show::seq(
                    "room.bring(",
                    [to.show(), format!("nth: {}", nth.show())].into_iter(),
                    ")",
                )
            }
            Event::BringAgain { to, nth } => {
                rt::show::seq(
                    "room.bring_again(",
                    [to.show(), format!("nth: {}", nth.show())].into_iter(),
                    ")",
                )
            }
            Event::BringAll { to } => {
                rt::show::seq("room.bring_all(", [to.show()].into_iter(), ")")
            }
            Event::Open { site } => {
                rt::show::seq("terminal.open(", [site.show()].into_iter(), ")")
            }
            Event::TogetherTerminalEdit { at, cut, add } => {
                rt::show::seq(
                    "terminal.edit(",
                    [
                        at.show(),
                        format!("cut: {}", cut.show()),
                        format!("add: {}", add.show()),
                    ]
                        .into_iter(),
                    ")",
                )
            }
            Event::TogetherTerminalUndo {} => {
                rt::show::seq("terminal.undo(", [].into_iter(), ")")
            }
            Event::TogetherTerminalRedo {} => {
                rt::show::seq("terminal.redo(", [].into_iter(), ")")
            }
            Event::Hear { lines } => {
                rt::show::seq("terminal.hear(", [lines.show()].into_iter(), ")")
            }
            Event::Say {} => rt::show::seq("terminal.say(", [].into_iter(), ")"),
            Event::Show_ {} => rt::show::seq("terminal.show(", [].into_iter(), ")"),
            Event::Play { told } => {
                rt::show::seq("terminal.play(", [told.show()].into_iter(), ")")
            }
        }
    }
}

/// What a rule gives, one variant per result type.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Out {
    Unit(()),
}

impl Show for Out {
    fn show(&self) -> String {
        match self {
            Out::Unit(v) => v.show(),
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
