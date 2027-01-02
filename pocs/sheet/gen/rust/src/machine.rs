//! The world, the machine, each handler operation, events and replies of traces.

use crate::rt::{self, Failure, R, Show};
use crate::rt::draw::Seen;
use crate::rt::program::{Check, LawDecl, Program, TestDecl};
use crate::seen::Typed;
use std::collections::{BTreeMap, BTreeSet};

/// Every state's value at one moment.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct World {
    /// `sheet.book.cells`
    pub cells: BTreeMap<crate::sheet::cell::Cell, crate::sheet::content::Content>,
    /// `sheet.book.values`
    pub values: BTreeMap<crate::sheet::cell::Cell, crate::sheet::value::Value>,
    /// `sheet.book.readers`
    pub readers: BTreeMap<crate::sheet::cell::Block, BTreeSet<crate::sheet::cell::Cell>>,
    /// `sheet.book.past`
    pub past: Vec<BTreeMap<crate::sheet::cell::Cell, crate::sheet::book::Change>>,
    /// `sheet.book.future`
    pub future: Vec<BTreeMap<crate::sheet::cell::Cell, crate::sheet::book::Change>>,
}

impl Show for World {
    fn show(&self) -> String {
        rt::show::seq(
            "World(",
            [
                format!("sheet.book.cells: {}", self.cells.show()),
                format!("sheet.book.values: {}", self.values.show()),
                format!("sheet.book.readers: {}", self.readers.show()),
                format!("sheet.book.past: {}", self.past.show()),
                format!("sheet.book.future: {}", self.future.show()),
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
    RemoveValues((crate::sheet::cell::Cell, crate::sheet::value::Value)),
    SetValuesAt(crate::sheet::cell::Cell, Option<crate::sheet::value::Value>),
    PushPast,
    SetFuture(Vec<BTreeMap<crate::sheet::cell::Cell, crate::sheet::book::Change>>),
    PushFuture,
    SetPast(Vec<BTreeMap<crate::sheet::cell::Cell, crate::sheet::book::Change>>),
    TakeReadersAt(crate::sheet::cell::Block, crate::sheet::cell::Cell),
    RemoveReaders((crate::sheet::cell::Block, BTreeSet<crate::sheet::cell::Cell>)),
    SetReadersAt(crate::sheet::cell::Block, Option<BTreeSet<crate::sheet::cell::Cell>>),
    SetCellsAt(crate::sheet::cell::Cell, Option<crate::sheet::content::Content>),
    RemoveCells((crate::sheet::cell::Cell, crate::sheet::content::Content)),
    PushOutSent,
}

impl Machine {
    /// `sheet.book.values.remove(value)`
    pub fn remove_values(&mut self, value: crate::sheet::cell::Cell) {
        let Some(old) = self.world.values.remove_entry(&value) else { return };
        self.log.push(Undo::RemoveValues(old));
    }
    /// `sheet.book.values[..] = value`
    pub fn set_values_at(
        &mut self,
        k0: crate::sheet::cell::Cell,
        value: crate::sheet::value::Value,
    ) {
        let old = self.world.values.insert(k0.clone(), value);
        self.log.push(Undo::SetValuesAt(k0, old));
    }
    /// `sheet.book.past.push(value)`
    pub fn push_past(
        &mut self,
        value: BTreeMap<crate::sheet::cell::Cell, crate::sheet::book::Change>,
    ) {
        self.world.past.push(value);
        self.log.push(Undo::PushPast);
    }
    /// `sheet.book.future = value`
    pub fn set_future(
        &mut self,
        value: Vec<BTreeMap<crate::sheet::cell::Cell, crate::sheet::book::Change>>,
    ) {
        let old = std::mem::replace(&mut self.world.future, value);
        self.log.push(Undo::SetFuture(old));
    }
    /// `sheet.book.future.push(value)`
    pub fn push_future(
        &mut self,
        value: BTreeMap<crate::sheet::cell::Cell, crate::sheet::book::Change>,
    ) {
        self.world.future.push(value);
        self.log.push(Undo::PushFuture);
    }
    /// `sheet.book.past = value`
    pub fn set_past(
        &mut self,
        value: Vec<BTreeMap<crate::sheet::cell::Cell, crate::sheet::book::Change>>,
    ) {
        let old = std::mem::replace(&mut self.world.past, value);
        self.log.push(Undo::SetPast(old));
    }
    /// `sheet.book.readers[..].remove(value)`
    pub fn take_readers_at(
        &mut self,
        k0: crate::sheet::cell::Block,
        value: crate::sheet::cell::Cell,
    ) -> R<()> {
        let Some(old) = rt::slot(&mut self.world.readers, &k0)?.take(&value) else {
            return Ok(())
        };
        self.log.push(Undo::TakeReadersAt(k0, old));
        Ok(())
    }
    /// `sheet.book.readers.remove(value)`
    pub fn remove_readers(&mut self, value: crate::sheet::cell::Block) {
        let Some(old) = self.world.readers.remove_entry(&value) else { return };
        self.log.push(Undo::RemoveReaders(old));
    }
    /// `sheet.book.readers[..] = value`
    pub fn set_readers_at(
        &mut self,
        k0: crate::sheet::cell::Block,
        value: BTreeSet<crate::sheet::cell::Cell>,
    ) {
        let old = self.world.readers.insert(k0.clone(), value);
        self.log.push(Undo::SetReadersAt(k0, old));
    }
    /// `sheet.book.cells[..] = value`
    pub fn set_cells_at(
        &mut self,
        k0: crate::sheet::cell::Cell,
        value: crate::sheet::content::Content,
    ) {
        let old = self.world.cells.insert(k0.clone(), value);
        self.log.push(Undo::SetCellsAt(k0, old));
    }
    /// `sheet.book.cells.remove(value)`
    pub fn remove_cells(&mut self, value: crate::sheet::cell::Cell) {
        let Some(old) = self.world.cells.remove_entry(&value) else { return };
        self.log.push(Undo::RemoveCells(old));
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
    Of0(crate::sheet::cell::Cell),
}

impl Program for Machine {
    type World = World;
    type Event = Event;
    type Out = Out;
    type Typed = Typed;
    type Thing = Thing;
    type Undo = Undo;
    fn start() -> R<Machine> {
        let cells = BTreeMap::new();
        let values = BTreeMap::new();
        let readers = BTreeMap::new();
        let past = Vec::new();
        let future = Vec::new();
        let begins = Handlers {
            out: PretendOut {
                sent: Vec::<String>::new(),
            },
        };
        Ok(Machine {
            world: World {
                cells,
                values,
                readers,
                past,
                future,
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
            Undo::RemoveValues(old) => {
                self.world.values.insert(old.0, old.1);
            }
            Undo::SetValuesAt(k0, old) => {
                rt::undo::entry(&mut self.world.values, k0, old);
            }
            Undo::PushPast => {
                self.world.past.pop();
            }
            Undo::SetFuture(old) => {
                self.world.future = old;
            }
            Undo::PushFuture => {
                self.world.future.pop();
            }
            Undo::SetPast(old) => {
                self.world.past = old;
            }
            Undo::TakeReadersAt(k0, old) => {
                rt::slot(&mut self.world.readers, &k0)?.insert(old);
            }
            Undo::RemoveReaders(old) => {
                self.world.readers.insert(old.0, old.1);
            }
            Undo::SetReadersAt(k0, old) => {
                rt::undo::entry(&mut self.world.readers, k0, old);
            }
            Undo::SetCellsAt(k0, old) => {
                rt::undo::entry(&mut self.world.cells, k0, old);
            }
            Undo::RemoveCells(old) => {
                self.world.cells.insert(old.0, old.1);
            }
            Undo::PushOutSent => {
                self.handlers.out.sent.pop();
            }
        }
        Ok(())
    }
    fn digest_world(world: &World) {
        rt::digest::value("sheet.book.cells", &world.cells);
        rt::digest::value("sheet.book.values", &world.values);
        rt::digest::value("sheet.book.readers", &world.readers);
        rt::digest::value("sheet.book.past", &world.past);
        rt::digest::value("sheet.book.future", &world.future);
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
            cells: if !whole && draw.keeps() {
                m.world.cells.clone()
            } else {
                crate::draw::map_cell_content(m, draw)?
            },
            values: if !whole && draw.keeps() {
                m.world.values.clone()
            } else {
                crate::draw::map_cell_value(m, draw)?
            },
            readers: if !whole && draw.keeps() {
                m.world.readers.clone()
            } else {
                crate::draw::map_block_set_cell(m, draw)?
            },
            past: if !whole && draw.keeps() {
                m.world.past.clone()
            } else {
                crate::draw::list_edit(m, draw)?
            },
            future: if !whole && draw.keeps() {
                m.world.future.clone()
            } else {
                crate::draw::list_edit(m, draw)?
            },
        })
    }
    fn random_event(&mut self, draw: &mut Draw<'_>, rule: usize) -> R<Event> {
        let m = self;
        match rule {
            0 => {
                draw.looks(&m.world);
                Ok(Event::Settle {
                    changed: crate::draw::set_cell(m, draw)?,
                })
            }
            1 => {
                draw.looks(&m.world);
                Ok(Event::Go {
                    r#move: crate::draw::r#move(m, draw)?,
                })
            }
            2 => {
                draw.looks(&m.world);
                Ok(Event::Put {
                    at: match draw.about(0) {
                        Some(Thing::Of0(v)) => v,
                        _ => crate::draw::cell(m, draw)?,
                    },
                    typed: crate::draw::text(m, draw)?,
                })
            }
            3 => {
                draw.looks(&m.world);
                Ok(Event::Open {
                    rows: crate::draw::list_list_text(m, draw)?,
                })
            }
            4 => {
                draw.looks(&m.world);
                Ok(Event::SheetBookInsert {
                    line: crate::draw::line(m, draw)?,
                })
            }
            5 => {
                draw.looks(&m.world);
                Ok(Event::SheetBookDelete {
                    line: crate::draw::line(m, draw)?,
                })
            }
            6 => {
                draw.looks(&m.world);
                Ok(Event::Undo {})
            }
            7 => {
                draw.looks(&m.world);
                Ok(Event::Redo {})
            }
            8 => {
                draw.looks(&m.world);
                Ok(Event::Run {
                    input: crate::draw::text(m, draw)?,
                    words: crate::draw::list_text(m, draw)?,
                })
            }
            9 => {
                draw.looks(&m.world);
                Ok(Event::Play {
                    spot: crate::draw::spot(m, draw)?,
                    what: crate::draw::typed(m, draw)?,
                })
            }
            10 => {
                draw.looks(&m.world);
                Ok(Event::SheetTestsCornerInsert {
                    near: crate::draw::near(m, draw)?,
                })
            }
            11 => {
                draw.looks(&m.world);
                Ok(Event::SheetTestsCornerDelete {
                    near: crate::draw::near(m, draw)?,
                })
            }
            _ => Err(rt::stop("E-GEN", "no law draws a call of this rule")),
        }
    }
    fn rule_of(event: &Event) -> usize {
        match event {
            Event::Settle { .. } => 0,
            Event::Go { .. } => 1,
            Event::Put { .. } => 2,
            Event::Open { .. } => 3,
            Event::SheetBookInsert { .. } => 4,
            Event::SheetBookDelete { .. } => 5,
            Event::Undo { .. } => 6,
            Event::Redo { .. } => 7,
            Event::Run { .. } => 8,
            Event::Play { .. } => 9,
            Event::SheetTestsCornerInsert { .. } => 10,
            Event::SheetTestsCornerDelete { .. } => 11,
        }
    }
    fn call(&mut self, event: &Event) -> R<Result<Out, Failure>> {
        Ok(
            match event {
                Event::Settle { changed } => {
                    rt::settle(crate::sheet::book::settle(self, changed))?.map(Out::Unit)
                }
                Event::Go { r#move } => {
                    rt::settle(crate::sheet::book::go(self, r#move))?.map(Out::Unit)
                }
                Event::Put { at, typed } => {
                    rt::settle(crate::sheet::book::put(self, at, typed))?.map(Out::Unit)
                }
                Event::Open { rows } => {
                    rt::settle(crate::sheet::book::open(self, rows))?.map(Out::Unit)
                }
                Event::SheetBookInsert { line } => {
                    rt::settle(crate::sheet::book::insert(self, line))?.map(Out::Unit)
                }
                Event::SheetBookDelete { line } => {
                    rt::settle(crate::sheet::book::delete(self, line))?.map(Out::Unit)
                }
                Event::Undo {} => {
                    rt::settle(crate::sheet::book::undo(self))?.map(Out::Unit)
                }
                Event::Redo {} => {
                    rt::settle(crate::sheet::book::redo(self))?.map(Out::Unit)
                }
                Event::Run { input, words } => {
                    rt::settle(crate::sheet::command::run(self, input, words))?
                        .map(Out::Unit)
                }
                Event::Play { spot, what } => {
                    rt::settle(crate::sheet::tests::corner::play(self, spot, what))?
                        .map(Out::Unit)
                }
                Event::SheetTestsCornerInsert { near } => {
                    rt::settle(crate::sheet::tests::corner::insert(self, near))?
                        .map(Out::Unit)
                }
                Event::SheetTestsCornerDelete { near } => {
                    rt::settle(crate::sheet::tests::corner::delete(self, near))?
                        .map(Out::Unit)
                }
            },
        )
    }
    fn things(world: &World, kind: usize) -> Vec<Thing> {
        match kind {
            0 => {
                world
                    .cells
                    .keys()
                    .chain(world.values.keys())
                    .cloned()
                    .map(Thing::Of0)
                    .collect()
            }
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

/// `out.write` of library `pipe`: in checks, its pretend runs.
pub fn out_write(m: &mut Machine, text: String) -> R<()> {
    m.push_out_sent(text.clone());
    Ok(())
}

/// `out.text` of library `pipe`: in checks, its pretend runs.
pub fn out_text(m: &mut Machine) -> R<String> {
    let sent = m.handlers.out.sent.clone();
    Ok(sent.join(""))
}

/// A call of a rule with its arguments, as a trace records it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Event {
    /// `sheet.book.settle`
    Settle { changed: BTreeSet<crate::sheet::cell::Cell> },
    /// `sheet.book.go`
    Go { r#move: crate::sheet::book::Move },
    /// `sheet.book.put`
    Put { at: crate::sheet::cell::Cell, typed: String },
    /// `sheet.book.open`
    Open { rows: Vec<Vec<String>> },
    /// `sheet.book.insert`
    SheetBookInsert { line: crate::sheet::cell::Line },
    /// `sheet.book.delete`
    SheetBookDelete { line: crate::sheet::cell::Line },
    /// `sheet.book.undo`
    Undo {},
    /// `sheet.book.redo`
    Redo {},
    /// `sheet.command.run`
    Run { input: String, words: Vec<String> },
    /// `sheet.tests.corner.play`
    Play {
        spot: crate::sheet::tests::corner::Spot,
        what: crate::sheet::tests::corner::Typed,
    },
    /// `sheet.tests.corner.insert`
    SheetTestsCornerInsert { near: crate::sheet::tests::corner::Near },
    /// `sheet.tests.corner.delete`
    SheetTestsCornerDelete { near: crate::sheet::tests::corner::Near },
}

impl Show for Event {
    fn show(&self) -> String {
        match self {
            Event::Settle { changed } => {
                rt::show::seq("book.settle(", [changed.show()].into_iter(), ")")
            }
            Event::Go { r#move } => {
                rt::show::seq("book.go(", [r#move.show()].into_iter(), ")")
            }
            Event::Put { at, typed } => {
                rt::show::seq(
                    "book.put(",
                    [at.show(), format!("typed: {}", typed.show())].into_iter(),
                    ")",
                )
            }
            Event::Open { rows } => {
                rt::show::seq("book.open(", [rows.show()].into_iter(), ")")
            }
            Event::SheetBookInsert { line } => {
                rt::show::seq("book.insert(", [line.show()].into_iter(), ")")
            }
            Event::SheetBookDelete { line } => {
                rt::show::seq("book.delete(", [line.show()].into_iter(), ")")
            }
            Event::Undo {} => rt::show::seq("book.undo(", [].into_iter(), ")"),
            Event::Redo {} => rt::show::seq("book.redo(", [].into_iter(), ")"),
            Event::Run { input, words } => {
                rt::show::seq(
                    "command.run(",
                    [input.show(), format!("words: {}", words.show())].into_iter(),
                    ")",
                )
            }
            Event::Play { spot, what } => {
                rt::show::seq(
                    "corner.play(",
                    [spot.show(), format!("what: {}", what.show())].into_iter(),
                    ")",
                )
            }
            Event::SheetTestsCornerInsert { near } => {
                rt::show::seq("corner.insert(", [near.show()].into_iter(), ")")
            }
            Event::SheetTestsCornerDelete { near } => {
                rt::show::seq("corner.delete(", [near.show()].into_iter(), ")")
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
