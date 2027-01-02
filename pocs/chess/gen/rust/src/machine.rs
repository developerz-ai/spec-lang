//! The world, the machine, each handler operation, events and replies of traces.

use crate::rt::{self, Failure, Int, Opt, R, Show};
use crate::rt::draw::Seen;
use crate::rt::program::{Check, LawDecl, Program, TestDecl};
use crate::seen::Typed;

/// Every state's value at one moment.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct World {
    /// `chess.game.current`
    pub current: crate::chess::position::Position,
    /// `chess.game.past`
    pub past: Vec<crate::chess::game::Ply>,
    /// `chess.game.claimed`
    pub claimed: Opt<crate::chess::ending::Reason>,
}

impl Show for World {
    fn show(&self) -> String {
        rt::show::seq(
            "World(",
            [
                format!("chess.game.current: {}", self.current.show()),
                format!("chess.game.past: {}", self.past.show()),
                format!("chess.game.claimed: {}", self.claimed.show()),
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
    SetCurrent(crate::chess::position::Position),
    SetPast(Vec<crate::chess::game::Ply>),
    SetClaimed(Opt<crate::chess::ending::Reason>),
    PushPast,
    PushOutSent,
}

impl Machine {
    /// `chess.game.current = value`
    pub fn set_current(&mut self, value: crate::chess::position::Position) {
        let old = std::mem::replace(&mut self.world.current, value);
        self.log.push(Undo::SetCurrent(old));
    }
    /// `chess.game.past = value`
    pub fn set_past(&mut self, value: Vec<crate::chess::game::Ply>) {
        let old = std::mem::replace(&mut self.world.past, value);
        self.log.push(Undo::SetPast(old));
    }
    /// `chess.game.claimed = value`
    pub fn set_claimed(&mut self, value: Opt<crate::chess::ending::Reason>) {
        let old = std::mem::replace(&mut self.world.claimed, value);
        self.log.push(Undo::SetClaimed(old));
    }
    /// `chess.game.past.push(value)`
    pub fn push_past(&mut self, value: crate::chess::game::Ply) {
        self.world.past.push(value);
        self.log.push(Undo::PushPast);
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
        let current = crate::chess::game::opening()?.to_owned();
        let past = Vec::new();
        let claimed = Opt::None;
        rt::claim(
            crate::conform::lawful(&current)?,
            "the initial value of chess.game.current",
        )?;
        rt::claim(
            crate::conform::option_claim(&claimed)?,
            "the initial value of chess.game.claimed",
        )?;
        let begins = Handlers {
            out: PretendOut {
                sent: Vec::<String>::new(),
            },
        };
        Ok(Machine {
            world: World { current, past, claimed },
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
            Undo::SetCurrent(old) => {
                self.world.current = old;
            }
            Undo::SetPast(old) => {
                self.world.past = old;
            }
            Undo::SetClaimed(old) => {
                self.world.claimed = old;
            }
            Undo::PushPast => {
                self.world.past.pop();
            }
            Undo::PushOutSent => {
                self.handlers.out.sent.pop();
            }
        }
        Ok(())
    }
    fn digest_world(world: &World) {
        rt::digest::value("chess.game.current", &world.current);
        rt::digest::value("chess.game.past", &world.past);
        rt::digest::value("chess.game.claimed", &world.claimed);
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
            current: if !whole && draw.keeps() {
                m.world.current.clone()
            } else {
                crate::draw::lawful(m, draw)?
            },
            past: if !whole && draw.keeps() {
                m.world.past.clone()
            } else {
                crate::draw::list_ply(m, draw)?
            },
            claimed: if !whole && draw.keeps() {
                m.world.claimed.clone()
            } else {
                crate::draw::option_claim(m, draw)?
            },
        })
    }
    fn random_event(&mut self, draw: &mut Draw<'_>, rule: usize) -> R<Event> {
        let m = self;
        match rule {
            17 => {
                Ok(Event::Begin {
                    n: crate::draw::near(m, draw)?,
                })
            }
            18 => {
                Ok(Event::Step {
                    n: crate::draw::pick(m, draw)?,
                })
            }
            _ => Err(rt::stop("E-GEN", "no law draws a call of this rule")),
        }
    }
    fn rule_of(event: &Event) -> usize {
        match event {
            Event::SetUp { .. } => 0,
            Event::ChessGamePlay { .. } => 1,
            Event::TakeBack { .. } => 2,
            Event::ClaimDraw { .. } => 3,
            Event::ChessOpponentAnswer { .. } => 4,
            Event::ShowBoard { .. } => 5,
            Event::New { .. } => 6,
            Event::Show_ { .. } => 7,
            Event::MovesOf { .. } => 8,
            Event::ChessTablePlay { .. } => 9,
            Event::ChessTableAnswer { .. } => 10,
            Event::Back { .. } => 11,
            Event::Claim { .. } => 12,
            Event::Score { .. } => 13,
            Event::Count { .. } => 14,
            Event::Best { .. } => 15,
            Event::PlayAll { .. } => 16,
            Event::Begin { .. } => 17,
            Event::Step { .. } => 18,
        }
    }
    fn call(&mut self, event: &Event) -> R<Result<Out, Failure>> {
        Ok(
            match event {
                Event::SetUp { p } => {
                    rt::settle(crate::chess::game::set_up(self, p))?.map(Out::Unit)
                }
                Event::ChessGamePlay { r#move } => {
                    rt::settle(crate::chess::game::play(self, r#move))?.map(Out::Unit)
                }
                Event::TakeBack {} => {
                    rt::settle(crate::chess::game::take_back(self))?.map(Out::Unit)
                }
                Event::ClaimDraw { before } => {
                    rt::settle(
                            crate::chess::game::claim_draw(self, Some(before.clone())),
                        )?
                        .map(Out::Reason)
                }
                Event::ChessOpponentAnswer { depth } => {
                    rt::settle(crate::chess::opponent::answer(self, Some(*depth)))?
                        .map(Out::Move)
                }
                Event::ShowBoard {} => {
                    rt::settle(crate::chess::table::show_board(self))?.map(Out::Unit)
                }
                Event::New { from } => {
                    rt::settle(crate::chess::table::new(self, Some(from.clone())))?
                        .map(Out::Unit)
                }
                Event::Show_ {} => {
                    rt::settle(crate::chess::table::show(self))?.map(Out::Unit)
                }
                Event::MovesOf { from } => {
                    rt::settle(crate::chess::table::moves_of(self, Some(from.clone())))?
                        .map(Out::Unit)
                }
                Event::ChessTablePlay { r#move } => {
                    rt::settle(crate::chess::table::play(self, r#move))?.map(Out::Unit)
                }
                Event::ChessTableAnswer { depth } => {
                    rt::settle(crate::chess::table::answer(self, Some(*depth)))?
                        .map(Out::Unit)
                }
                Event::Back {} => {
                    rt::settle(crate::chess::table::back(self))?.map(Out::Unit)
                }
                Event::Claim { before } => {
                    rt::settle(crate::chess::table::claim(self, Some(before.clone())))?
                        .map(Out::Unit)
                }
                Event::Score {} => {
                    rt::settle(crate::chess::table::score(self))?.map(Out::Unit)
                }
                Event::Count { depth, from } => {
                    rt::settle(
                            crate::chess::table::count(self, *depth, Some(from.clone())),
                        )?
                        .map(Out::Unit)
                }
                Event::Best { depth, from } => {
                    rt::settle(
                            crate::chess::table::best(self, *depth, Some(from.clone())),
                        )?
                        .map(Out::Unit)
                }
                Event::PlayAll { score } => {
                    rt::settle(crate::chess::tests::games::play_all(self, score))?
                        .map(Out::Unit)
                }
                Event::Begin { n } => {
                    rt::settle(crate::chess::tests::walk::begin(self, *n))?
                        .map(Out::Unit)
                }
                Event::Step { n } => {
                    rt::settle(crate::chess::tests::walk::step(self, *n))?.map(Out::Unit)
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
    /// `chess.game.set_up`
    SetUp { p: crate::chess::position::Position },
    /// `chess.game.play`
    ChessGamePlay { r#move: crate::chess::moves::Move },
    /// `chess.game.take_back`
    TakeBack {},
    /// `chess.game.claim_draw`
    ClaimDraw { before: Opt<crate::chess::moves::Move> },
    /// `chess.opponent.answer`
    ChessOpponentAnswer { depth: Int },
    /// `chess.table.show_board`
    ShowBoard {},
    /// `chess.table.new`
    New { from: String },
    /// `chess.table.show`
    Show_ {},
    /// `chess.table.moves_of`
    MovesOf { from: Opt<String> },
    /// `chess.table.play`
    ChessTablePlay { r#move: String },
    /// `chess.table.answer`
    ChessTableAnswer { depth: Int },
    /// `chess.table.back`
    Back {},
    /// `chess.table.claim`
    Claim { before: Opt<String> },
    /// `chess.table.score`
    Score {},
    /// `chess.table.count`
    Count { depth: Int, from: String },
    /// `chess.table.best`
    Best { depth: Int, from: String },
    /// `chess.tests.games.play_all`
    PlayAll { score: String },
    /// `chess.tests.walk.begin`
    Begin { n: Int },
    /// `chess.tests.walk.step`
    Step { n: Int },
}

impl Show for Event {
    fn show(&self) -> String {
        match self {
            Event::SetUp { p } => {
                rt::show::seq("game.set_up(", [p.show()].into_iter(), ")")
            }
            Event::ChessGamePlay { r#move } => {
                rt::show::seq("game.play(", [r#move.show()].into_iter(), ")")
            }
            Event::TakeBack {} => rt::show::seq("game.take_back(", [].into_iter(), ")"),
            Event::ClaimDraw { before } => {
                rt::show::seq("game.claim_draw(", [before.show()].into_iter(), ")")
            }
            Event::ChessOpponentAnswer { depth } => {
                rt::show::seq("opponent.answer(", [depth.show()].into_iter(), ")")
            }
            Event::ShowBoard {} => {
                rt::show::seq("table.show_board(", [].into_iter(), ")")
            }
            Event::New { from } => {
                rt::show::seq("table.new(", [from.show()].into_iter(), ")")
            }
            Event::Show_ {} => rt::show::seq("table.show(", [].into_iter(), ")"),
            Event::MovesOf { from } => {
                rt::show::seq("table.moves_of(", [from.show()].into_iter(), ")")
            }
            Event::ChessTablePlay { r#move } => {
                rt::show::seq("table.play(", [r#move.show()].into_iter(), ")")
            }
            Event::ChessTableAnswer { depth } => {
                rt::show::seq("table.answer(", [depth.show()].into_iter(), ")")
            }
            Event::Back {} => rt::show::seq("table.back(", [].into_iter(), ")"),
            Event::Claim { before } => {
                rt::show::seq("table.claim(", [before.show()].into_iter(), ")")
            }
            Event::Score {} => rt::show::seq("table.score(", [].into_iter(), ")"),
            Event::Count { depth, from } => {
                rt::show::seq(
                    "table.count(",
                    [depth.show(), format!("from: {}", from.show())].into_iter(),
                    ")",
                )
            }
            Event::Best { depth, from } => {
                rt::show::seq(
                    "table.best(",
                    [depth.show(), format!("from: {}", from.show())].into_iter(),
                    ")",
                )
            }
            Event::PlayAll { score } => {
                rt::show::seq("games.play_all(", [score.show()].into_iter(), ")")
            }
            Event::Begin { n } => {
                rt::show::seq("walk.begin(", [n.show()].into_iter(), ")")
            }
            Event::Step { n } => rt::show::seq("walk.step(", [n.show()].into_iter(), ")"),
        }
    }
}

/// What a rule gives, one variant per result type.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Out {
    Unit(()),
    Reason(crate::chess::ending::Reason),
    Move(crate::chess::moves::Move),
}

impl Show for Out {
    fn show(&self) -> String {
        match self {
            Out::Unit(v) => v.show(),
            Out::Reason(v) => v.show(),
            Out::Move(v) => v.show(),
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
