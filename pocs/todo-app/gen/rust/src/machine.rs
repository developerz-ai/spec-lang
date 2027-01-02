//! The world, the machine, each handler operation, events and replies of traces.

use crate::rt::{self, Failure, Int, Opt, R, Show};
use crate::rt::draw::Seen;
use crate::rt::program::{Check, LawDecl, Program, TestDecl};
use crate::seen::Typed;
use std::collections::{BTreeMap, BTreeSet};

/// Every state's value at one moment.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct World {
    /// `todo.board.tasks`
    pub tasks: BTreeMap<Int, crate::todo::model::Task>,
    /// `todo.board.next_no`
    pub next_no: Int,
}

impl Show for World {
    fn show(&self) -> String {
        rt::show::seq(
            "World(",
            [
                format!("todo.board.tasks: {}", self.tasks.show()),
                format!("todo.board.next_no: {}", self.next_no.show()),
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
    SetTasksAt(Int, Option<crate::todo::model::Task>),
    SetNextNo(Int),
    SetTasksAtStatus(Int, crate::todo::model::Status),
    SetTasksAtTitle(Int, String),
    RemoveTasks((Int, crate::todo::model::Task)),
    PushOutSent,
}

impl Machine {
    /// `todo.board.tasks[..] = value`
    pub fn set_tasks_at(&mut self, k0: Int, value: crate::todo::model::Task) {
        let old = self.world.tasks.insert(k0, value);
        self.log.push(Undo::SetTasksAt(k0, old));
    }
    /// `todo.board.next_no = value`
    pub fn set_next_no(&mut self, value: Int) {
        let old = std::mem::replace(&mut self.world.next_no, value);
        self.log.push(Undo::SetNextNo(old));
    }
    /// `todo.board.tasks[..].status = value`
    pub fn set_tasks_at_status(
        &mut self,
        k0: Int,
        value: crate::todo::model::Status,
    ) -> R<()> {
        let old = std::mem::replace(
            &mut rt::slot(&mut self.world.tasks, &k0)?.status,
            value,
        );
        self.log.push(Undo::SetTasksAtStatus(k0, old));
        Ok(())
    }
    /// `todo.board.tasks[..].title = value`
    pub fn set_tasks_at_title(&mut self, k0: Int, value: String) -> R<()> {
        let old = std::mem::replace(
            &mut rt::slot(&mut self.world.tasks, &k0)?.title,
            value,
        );
        self.log.push(Undo::SetTasksAtTitle(k0, old));
        Ok(())
    }
    /// `todo.board.tasks.remove(value)`
    pub fn remove_tasks(&mut self, value: Int) {
        let Some(old) = self.world.tasks.remove_entry(&value) else { return };
        self.log.push(Undo::RemoveTasks(old));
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
        let tasks = BTreeMap::new();
        let next_no = 1;
        rt::claim(
            crate::conform::map_task_no_task(&tasks)?,
            "the initial value of todo.board.tasks",
        )?;
        rt::claim(
            crate::conform::task_no(&next_no)?,
            "the initial value of todo.board.next_no",
        )?;
        let begins = Handlers {
            out: PretendOut {
                sent: Vec::<String>::new(),
            },
        };
        Ok(Machine {
            world: World { tasks, next_no },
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
            Undo::SetTasksAt(k0, old) => {
                rt::undo::entry(&mut self.world.tasks, k0, old);
            }
            Undo::SetNextNo(old) => {
                self.world.next_no = old;
            }
            Undo::SetTasksAtStatus(k0, old) => {
                rt::slot(&mut self.world.tasks, &k0)?.status = old;
            }
            Undo::SetTasksAtTitle(k0, old) => {
                rt::slot(&mut self.world.tasks, &k0)?.title = old;
            }
            Undo::RemoveTasks(old) => {
                self.world.tasks.insert(old.0, old.1);
            }
            Undo::PushOutSent => {
                self.handlers.out.sent.pop();
            }
        }
        Ok(())
    }
    fn digest_world(world: &World) {
        rt::digest::value("todo.board.tasks", &world.tasks);
        rt::digest::value("todo.board.next_no", &world.next_no);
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
            tasks: if !whole && draw.keeps() {
                m.world.tasks.clone()
            } else {
                crate::draw::map_task_no_task(m, draw)?
            },
            next_no: if !whole && draw.keeps() {
                m.world.next_no
            } else {
                crate::draw::task_no(m, draw)?
            },
        })
    }
    fn random_event(&mut self, draw: &mut Draw<'_>, rule: usize) -> R<Event> {
        let m = self;
        match rule {
            0 => {
                draw.looks(&m.world);
                Ok(Event::Add {
                    title: crate::draw::title(m, draw)?,
                    priority: crate::draw::priority(m, draw)?,
                    tags: crate::draw::set_tag(m, draw)?,
                })
            }
            1 => {
                draw.looks(&m.world);
                Ok(Event::List {
                    all: crate::draw::bool(m, draw)?,
                    tag: crate::draw::option_tag(m, draw)?,
                })
            }
            2 => {
                draw.looks(&m.world);
                Ok(Event::Done {
                    no: match draw.about(0) {
                        Some(Thing::Of0(v)) => v,
                        _ => crate::draw::task_no(m, draw)?,
                    },
                })
            }
            3 => {
                draw.looks(&m.world);
                Ok(Event::Reopen {
                    no: match draw.about(0) {
                        Some(Thing::Of0(v)) => v,
                        _ => crate::draw::task_no(m, draw)?,
                    },
                })
            }
            4 => {
                draw.looks(&m.world);
                Ok(Event::Rename {
                    no: match draw.about(0) {
                        Some(Thing::Of0(v)) => v,
                        _ => crate::draw::task_no(m, draw)?,
                    },
                    title: crate::draw::title(m, draw)?,
                })
            }
            5 => {
                draw.looks(&m.world);
                Ok(Event::Remove {
                    no: match draw.about(0) {
                        Some(Thing::Of0(v)) => v,
                        _ => crate::draw::task_no(m, draw)?,
                    },
                })
            }
            6 => {
                draw.looks(&m.world);
                Ok(Event::Clear {})
            }
            7 => {
                draw.looks(&m.world);
                Ok(Event::Stats {})
            }
            _ => Err(rt::stop("E-GEN", "no law draws a call of this rule")),
        }
    }
    fn rule_of(event: &Event) -> usize {
        match event {
            Event::Add { .. } => 0,
            Event::List { .. } => 1,
            Event::Done { .. } => 2,
            Event::Reopen { .. } => 3,
            Event::Rename { .. } => 4,
            Event::Remove { .. } => 5,
            Event::Clear { .. } => 6,
            Event::Stats { .. } => 7,
        }
    }
    fn call(&mut self, event: &Event) -> R<Result<Out, Failure>> {
        Ok(
            match event {
                Event::Add { title, priority, tags } => {
                    rt::settle(
                            crate::todo::board::add(
                                self,
                                title,
                                Some(priority.clone()),
                                Some(tags.clone()),
                            ),
                        )?
                        .map(Out::Int)
                }
                Event::List { all, tag } => {
                    rt::settle(
                            crate::todo::board::list(self, Some(*all), Some(tag.clone())),
                        )?
                        .map(Out::Unit)
                }
                Event::Done { no } => {
                    rt::settle(crate::todo::board::done(self, *no))?.map(Out::Unit)
                }
                Event::Reopen { no } => {
                    rt::settle(crate::todo::board::reopen(self, *no))?.map(Out::Unit)
                }
                Event::Rename { no, title } => {
                    rt::settle(crate::todo::board::rename(self, *no, title))?
                        .map(Out::Unit)
                }
                Event::Remove { no } => {
                    rt::settle(crate::todo::board::remove(self, *no))?.map(Out::Unit)
                }
                Event::Clear {} => {
                    rt::settle(crate::todo::board::clear(self))?.map(Out::Int)
                }
                Event::Stats {} => {
                    rt::settle(crate::todo::board::stats(self))?.map(Out::Unit)
                }
            },
        )
    }
    fn things(world: &World, kind: usize) -> Vec<Thing> {
        match kind {
            0 => world.tasks.keys().cloned().map(Thing::Of0).collect(),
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
    /// `todo.board.add`
    Add {
        title: String,
        priority: crate::todo::model::Priority,
        tags: BTreeSet<String>,
    },
    /// `todo.board.list`
    List { all: bool, tag: Opt<String> },
    /// `todo.board.done`
    Done { no: Int },
    /// `todo.board.reopen`
    Reopen { no: Int },
    /// `todo.board.rename`
    Rename { no: Int, title: String },
    /// `todo.board.remove`
    Remove { no: Int },
    /// `todo.board.clear`
    Clear {},
    /// `todo.board.stats`
    Stats {},
}

impl Show for Event {
    fn show(&self) -> String {
        match self {
            Event::Add { title, priority, tags } => {
                rt::show::seq(
                    "board.add(",
                    [
                        title.show(),
                        format!("priority: {}", priority.show()),
                        format!("tags: {}", tags.show()),
                    ]
                        .into_iter(),
                    ")",
                )
            }
            Event::List { all, tag } => {
                rt::show::seq(
                    "board.list(",
                    [all.show(), format!("tag: {}", tag.show())].into_iter(),
                    ")",
                )
            }
            Event::Done { no } => {
                rt::show::seq("board.done(", [no.show()].into_iter(), ")")
            }
            Event::Reopen { no } => {
                rt::show::seq("board.reopen(", [no.show()].into_iter(), ")")
            }
            Event::Rename { no, title } => {
                rt::show::seq(
                    "board.rename(",
                    [no.show(), format!("title: {}", title.show())].into_iter(),
                    ")",
                )
            }
            Event::Remove { no } => {
                rt::show::seq("board.remove(", [no.show()].into_iter(), ")")
            }
            Event::Clear {} => rt::show::seq("board.clear(", [].into_iter(), ")"),
            Event::Stats {} => rt::show::seq("board.stats(", [].into_iter(), ")"),
        }
    }
}

/// What a rule gives, one variant per result type.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Out {
    Unit(()),
    Int(Int),
}

impl Show for Out {
    fn show(&self) -> String {
        match self {
            Out::Unit(v) => v.show(),
            Out::Int(v) => v.show(),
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
