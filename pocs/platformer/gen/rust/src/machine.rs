//! The world, the machine, each handler operation, events and replies of traces.

use crate::rt::{self, Failure, Int, R, Show};
use crate::rt::draw::Seen;
use crate::rt::program::{Check, LawDecl, Program, TestDecl};
use crate::seen::Typed;
use std::collections::{BTreeMap, BTreeSet};

/// Every state's value at one moment.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct World {
    /// `hop.world.stage`
    pub stage: crate::hop::model::Level,
    /// `hop.world.ticks`
    pub ticks: Int,
    /// `hop.world.player`
    pub player: crate::hop::model::Player,
    /// `hop.world.taken`
    pub taken: BTreeSet<Int>,
    /// `hop.world.crawlers`
    pub crawlers: BTreeMap<Int, crate::hop::model::Crawler>,
    /// `hop.world.lives`
    pub lives: Int,
    /// `hop.world.mode`
    pub mode: crate::hop::model::Mode,
}

impl Show for World {
    fn show(&self) -> String {
        rt::show::seq(
            "World(",
            [
                format!("hop.world.stage: {}", self.stage.show()),
                format!("hop.world.ticks: {}", self.ticks.show()),
                format!("hop.world.player: {}", self.player.show()),
                format!("hop.world.taken: {}", self.taken.show()),
                format!("hop.world.crawlers: {}", self.crawlers.show()),
                format!("hop.world.lives: {}", self.lives.show()),
                format!("hop.world.mode: {}", self.mode.show()),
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
    SetStage(Box<crate::hop::model::Level>),
    SetTicks(Int),
    SetPlayer(crate::hop::model::Player),
    SetTaken(BTreeSet<Int>),
    SetCrawlers(BTreeMap<Int, crate::hop::model::Crawler>),
    SetCrawlersAt(Int, Option<crate::hop::model::Crawler>),
    SetLives(Int),
    SetMode(crate::hop::model::Mode),
    InsertTaken(Int),
    RemoveCrawlers((Int, crate::hop::model::Crawler)),
    PushOutSent,
}

impl Machine {
    /// `hop.world.stage = value`
    pub fn set_stage(&mut self, value: crate::hop::model::Level) {
        let old = std::mem::replace(&mut self.world.stage, value);
        self.log.push(Undo::SetStage(Box::new(old)));
    }
    /// `hop.world.ticks = value`
    pub fn set_ticks(&mut self, value: Int) {
        let old = std::mem::replace(&mut self.world.ticks, value);
        self.log.push(Undo::SetTicks(old));
    }
    /// `hop.world.player = value`
    pub fn set_player(&mut self, value: crate::hop::model::Player) {
        let old = std::mem::replace(&mut self.world.player, value);
        self.log.push(Undo::SetPlayer(old));
    }
    /// `hop.world.taken = value`
    pub fn set_taken(&mut self, value: BTreeSet<Int>) {
        let old = std::mem::replace(&mut self.world.taken, value);
        self.log.push(Undo::SetTaken(old));
    }
    /// `hop.world.crawlers = value`
    pub fn set_crawlers(&mut self, value: BTreeMap<Int, crate::hop::model::Crawler>) {
        let old = std::mem::replace(&mut self.world.crawlers, value);
        self.log.push(Undo::SetCrawlers(old));
    }
    /// `hop.world.crawlers[..] = value`
    pub fn set_crawlers_at(&mut self, k0: Int, value: crate::hop::model::Crawler) {
        let old = self.world.crawlers.insert(k0, value);
        self.log.push(Undo::SetCrawlersAt(k0, old));
    }
    /// `hop.world.lives = value`
    pub fn set_lives(&mut self, value: Int) {
        let old = std::mem::replace(&mut self.world.lives, value);
        self.log.push(Undo::SetLives(old));
    }
    /// `hop.world.mode = value`
    pub fn set_mode(&mut self, value: crate::hop::model::Mode) {
        let old = std::mem::replace(&mut self.world.mode, value);
        self.log.push(Undo::SetMode(old));
    }
    /// `hop.world.taken.insert(value)`
    pub fn insert_taken(&mut self, value: Int) {
        let old = value;
        if !self.world.taken.insert(value) {
            return;
        }
        self.log.push(Undo::InsertTaken(old));
    }
    /// `hop.world.crawlers.remove(value)`
    pub fn remove_crawlers(&mut self, value: Int) {
        let Some(old) = self.world.crawlers.remove_entry(&value) else { return };
        self.log.push(Undo::RemoveCrawlers(old));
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
        let stage = crate::hop::levels::meadow()?.to_owned();
        let ticks = 0;
        let player = crate::hop::model::Player::new(
            crate::hop::levels::meadow()?.start.clone(),
            None,
            None,
            None,
            None,
            None,
            None,
        )?;
        let taken = BTreeSet::new();
        let crawlers = BTreeMap::new();
        let lives = 3;
        let mode = crate::hop::model::Mode::Playing;
        rt::claim(
            crate::conform::range_0_3(&lives)?,
            "the initial value of hop.world.lives",
        )?;
        let begins = Handlers {
            out: PretendOut {
                sent: Vec::<String>::new(),
            },
        };
        Ok(Machine {
            world: World {
                stage,
                ticks,
                player,
                taken,
                crawlers,
                lives,
                mode,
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
            Undo::SetStage(old) => {
                let old = *old;
                self.world.stage = old;
            }
            Undo::SetTicks(old) => {
                self.world.ticks = old;
            }
            Undo::SetPlayer(old) => {
                self.world.player = old;
            }
            Undo::SetTaken(old) => {
                self.world.taken = old;
            }
            Undo::SetCrawlers(old) => {
                self.world.crawlers = old;
            }
            Undo::SetCrawlersAt(k0, old) => {
                rt::undo::entry(&mut self.world.crawlers, k0, old);
            }
            Undo::SetLives(old) => {
                self.world.lives = old;
            }
            Undo::SetMode(old) => {
                self.world.mode = old;
            }
            Undo::InsertTaken(old) => {
                self.world.taken.remove(&old);
            }
            Undo::RemoveCrawlers(old) => {
                self.world.crawlers.insert(old.0, old.1);
            }
            Undo::PushOutSent => {
                self.handlers.out.sent.pop();
            }
        }
        Ok(())
    }
    fn digest_world(world: &World) {
        rt::digest::value("hop.world.stage", &world.stage);
        rt::digest::value("hop.world.ticks", &world.ticks);
        rt::digest::value("hop.world.player", &world.player);
        rt::digest::value("hop.world.taken", &world.taken);
        rt::digest::value("hop.world.crawlers", &world.crawlers);
        rt::digest::value("hop.world.lives", &world.lives);
        rt::digest::value("hop.world.mode", &world.mode);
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
            stage: if !whole && draw.keeps() {
                m.world.stage.clone()
            } else {
                crate::draw::level(m, draw)?
            },
            ticks: if !whole && draw.keeps() {
                m.world.ticks
            } else {
                crate::draw::int(m, draw)?
            },
            player: if !whole && draw.keeps() {
                m.world.player.clone()
            } else {
                crate::draw::player(m, draw)?
            },
            taken: if !whole && draw.keeps() {
                m.world.taken.clone()
            } else {
                crate::draw::set_int(m, draw)?
            },
            crawlers: if !whole && draw.keeps() {
                m.world.crawlers.clone()
            } else {
                crate::draw::map_int_crawler(m, draw)?
            },
            lives: if !whole && draw.keeps() {
                m.world.lives
            } else {
                crate::draw::range_0_3(m, draw)?
            },
            mode: if !whole && draw.keeps() {
                m.world.mode.clone()
            } else {
                crate::draw::mode(m, draw)?
            },
        })
    }
    fn random_event(&mut self, draw: &mut Draw<'_>, rule: usize) -> R<Event> {
        let m = self;
        match rule {
            10 => {
                Ok(Event::Start {
                    level: crate::draw::level_no(m, draw)?,
                })
            }
            11 => {
                Ok(Event::Lose {
                    why: crate::draw::text(m, draw)?,
                })
            }
            12 => {
                Ok(Event::Step {
                    pad: crate::draw::pad(m, draw)?,
                })
            }
            _ => Err(rt::stop("E-GEN", "no law draws a call of this rule")),
        }
    }
    fn rule_of(event: &Event) -> usize {
        match event {
            Event::ClearBackground { .. } => 0,
            Event::BeginMode3d { .. } => 1,
            Event::EndMode3d { .. } => 2,
            Event::BeginLit { .. } => 3,
            Event::EndLit { .. } => 4,
            Event::DrawCube { .. } => 5,
            Event::DrawCubeWires { .. } => 6,
            Event::DrawModel { .. } => 7,
            Event::DrawText { .. } => 8,
            Event::Present { .. } => 9,
            Event::Start { .. } => 10,
            Event::Lose { .. } => 11,
            Event::Step { .. } => 12,
        }
    }
    fn call(&mut self, event: &Event) -> R<Result<Out, Failure>> {
        Ok(
            match event {
                Event::ClearBackground { color } => {
                    rt::settle(
                            crate::hop::screen::clear_background(self, color.clone()),
                        )?
                        .map(Out::Unit)
                }
                Event::BeginMode3d { eye, target } => {
                    rt::settle(
                            crate::hop::screen::begin_mode_3d(
                                self,
                                eye.clone(),
                                target.clone(),
                            ),
                        )?
                        .map(Out::Unit)
                }
                Event::EndMode3d {} => {
                    rt::settle(crate::hop::screen::end_mode_3d(self))?.map(Out::Unit)
                }
                Event::BeginLit { time } => {
                    rt::settle(crate::hop::screen::begin_lit(self, *time))?
                        .map(Out::Unit)
                }
                Event::EndLit {} => {
                    rt::settle(crate::hop::screen::end_lit(self))?.map(Out::Unit)
                }
                Event::DrawCube { r#box, color } => {
                    rt::settle(
                            crate::hop::screen::draw_cube(
                                self,
                                r#box.clone(),
                                color.clone(),
                            ),
                        )?
                        .map(Out::Unit)
                }
                Event::DrawCubeWires { r#box, color } => {
                    rt::settle(
                            crate::hop::screen::draw_cube_wires(
                                self,
                                r#box.clone(),
                                color.clone(),
                            ),
                        )?
                        .map(Out::Unit)
                }
                Event::DrawModel { asset, at, yaw } => {
                    rt::settle(
                            crate::hop::screen::draw_model(
                                self,
                                asset.clone(),
                                at.clone(),
                                *yaw,
                            ),
                        )?
                        .map(Out::Unit)
                }
                Event::DrawText { text, x, y, size, color } => {
                    rt::settle(
                            crate::hop::screen::draw_text(
                                self,
                                text.clone(),
                                *x,
                                *y,
                                *size,
                                color.clone(),
                            ),
                        )?
                        .map(Out::Unit)
                }
                Event::Present {} => {
                    rt::settle(crate::hop::screen::present(self))?.map(Out::Unit)
                }
                Event::Start { level } => {
                    rt::settle(crate::hop::world::start(self, *level))?.map(Out::Unit)
                }
                Event::Lose { why } => {
                    rt::settle(crate::hop::world::lose(self, why))?.map(Out::Unit)
                }
                Event::Step { pad } => {
                    rt::settle(crate::hop::world::step(self, pad))?.map(Out::Unit)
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
    /// `hop.screen.clear_background`
    ClearBackground { color: crate::hop::model::Rgb },
    /// `hop.screen.begin_mode_3d`
    BeginMode3d { eye: crate::hop::geom::Vec3, target: crate::hop::geom::Vec3 },
    /// `hop.screen.end_mode_3d`
    EndMode3d {},
    /// `hop.screen.begin_lit`
    BeginLit { time: Int },
    /// `hop.screen.end_lit`
    EndLit {},
    /// `hop.screen.draw_cube`
    DrawCube { r#box: crate::hop::geom::Box_, color: crate::hop::model::Rgb },
    /// `hop.screen.draw_cube_wires`
    DrawCubeWires { r#box: crate::hop::geom::Box_, color: crate::hop::model::Rgb },
    /// `hop.screen.draw_model`
    DrawModel { asset: crate::hop::render::Asset, at: crate::hop::geom::Vec3, yaw: Int },
    /// `hop.screen.draw_text`
    DrawText { text: String, x: Int, y: Int, size: Int, color: crate::hop::model::Rgb },
    /// `hop.screen.present`
    Present {},
    /// `hop.world.start`
    Start { level: Int },
    /// `hop.world.lose`
    Lose { why: String },
    /// `hop.world.step`
    Step { pad: crate::hop::model::Pad },
}

impl Show for Event {
    fn show(&self) -> String {
        match self {
            Event::ClearBackground { color } => {
                rt::show::seq(
                    "screen.clear_background(",
                    [color.show()].into_iter(),
                    ")",
                )
            }
            Event::BeginMode3d { eye, target } => {
                rt::show::seq(
                    "screen.begin_mode_3d(",
                    [eye.show(), format!("target: {}", target.show())].into_iter(),
                    ")",
                )
            }
            Event::EndMode3d {} => {
                rt::show::seq("screen.end_mode_3d(", [].into_iter(), ")")
            }
            Event::BeginLit { time } => {
                rt::show::seq("screen.begin_lit(", [time.show()].into_iter(), ")")
            }
            Event::EndLit {} => rt::show::seq("screen.end_lit(", [].into_iter(), ")"),
            Event::DrawCube { r#box, color } => {
                rt::show::seq(
                    "screen.draw_cube(",
                    [r#box.show(), format!("color: {}", color.show())].into_iter(),
                    ")",
                )
            }
            Event::DrawCubeWires { r#box, color } => {
                rt::show::seq(
                    "screen.draw_cube_wires(",
                    [r#box.show(), format!("color: {}", color.show())].into_iter(),
                    ")",
                )
            }
            Event::DrawModel { asset, at, yaw } => {
                rt::show::seq(
                    "screen.draw_model(",
                    [
                        asset.show(),
                        format!("at: {}", at.show()),
                        format!("yaw: {}", yaw.show()),
                    ]
                        .into_iter(),
                    ")",
                )
            }
            Event::DrawText { text, x, y, size, color } => {
                rt::show::seq(
                    "screen.draw_text(",
                    [
                        text.show(),
                        format!("x: {}", x.show()),
                        format!("y: {}", y.show()),
                        format!("size: {}", size.show()),
                        format!("color: {}", color.show()),
                    ]
                        .into_iter(),
                    ")",
                )
            }
            Event::Present {} => rt::show::seq("screen.present(", [].into_iter(), ")"),
            Event::Start { level } => {
                rt::show::seq("world.start(", [level.show()].into_iter(), ")")
            }
            Event::Lose { why } => {
                rt::show::seq("world.lose(", [why.show()].into_iter(), ")")
            }
            Event::Step { pad } => {
                rt::show::seq("world.step(", [pad.show()].into_iter(), ")")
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
