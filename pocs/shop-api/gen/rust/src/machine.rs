//! The world, the machine, each handler operation, events and replies of traces.

use crate::rt::{self, Failure, Int, Opt, R, Show};
use crate::rt::draw::Seen;
use crate::rt::program::{Check, LawDecl, Program, TestDecl};
use crate::seen::Typed;
use std::collections::BTreeMap;
use crate::rt::id::Id;
use crate::rt::time::Time;
use crate::rt::token::Token;
use crate::rt::url::Url;

/// Every state's value at one moment.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct World {
    /// `shop.Order`
    pub order: BTreeMap<Id, crate::shop::Order>,
    /// `shop.goods`
    pub goods: BTreeMap<String, crate::shop::Good>,
    /// `shop.cards`
    pub cards: BTreeMap<Id, crate::units::Eur>,
    /// `shop.payments`
    pub payments: Vec<crate::shop::Payment>,
    /// `shop.keys`
    pub keys: BTreeMap<String, Id>,
}

impl Show for World {
    fn show(&self) -> String {
        rt::show::seq(
            "World(",
            [
                format!("shop.Order: {}", self.order.show()),
                format!("shop.goods: {}", self.goods.show()),
                format!("shop.cards: {}", self.cards.show()),
                format!("shop.payments: {}", self.payments.show()),
                format!("shop.keys: {}", self.keys.show()),
            ]
                .into_iter(),
            ")",
        )
    }
}

/// What waits, what falls due and what is under way: a part of each commit that no program sees.
#[derive(Clone, Debug)]
pub struct Kernel {
    /// `kernel.now`
    pub now: Time,
    /// `kernel.counters`
    pub counters: crate::kernel::Counters,
    /// `kernel.queue`
    pub queue: Vec<crate::kernel::Queued>,
    /// `kernel.dead`
    pub dead: Vec<crate::kernel::Dead>,
    /// `kernel.awake`
    pub awake: BTreeMap<Int, crate::kernel::Turn>,
    /// `kernel.http_call_runs`
    pub http_call_runs: BTreeMap<Int, crate::kernel::HttpCallRun>,
    /// `kernel.due_next`
    pub due_next: BTreeMap<String, Time>,
}

/// The state of `PretendOut`, what tests run for `out`.
#[derive(Clone, Debug, PartialEq)]
pub struct PretendOut {
    pub sent: Vec<String>,
}

/// The state of `Answers`, what tests run for `http`.
#[derive(Clone, Debug, PartialEq)]
pub struct Answers {
    pub came: Vec<crate::http::Call>,
    pub said: Vec<crate::http::Reply>,
}

/// Every handler's pretend state.
#[derive(Clone, Debug)]
pub struct Handlers {
    pub out: PretendOut,
    pub http: Answers,
}

/// One run of the program: the world and the handlers' state, with what an open step puts back.
#[derive(Clone, Debug)]
pub struct Machine {
    pub world: World,
    pub handlers: Handlers,
    /// What they began with, for a run that goes on from this one.
    pub begins: Handlers,
    log: rt::undo::Log<Undo>,
    pub kernel: Kernel,
    pub between: rt::world::Between<Machine>,
    pub strand: Option<rt::task::Strand<Machine>>,
}

/// What puts one write back: the keys that lead to its place, and what was there.
#[derive(Clone, Debug)]
pub enum Undo {
    SetAwakeAt(Int, Option<crate::kernel::Turn>),
    RemoveAwake((Int, crate::kernel::Turn)),
    SetHttpCallRunsAt(Int, Box<Option<crate::kernel::HttpCallRun>>),
    SetCountersStarts(Int),
    SetHttpCallRunsAtBegan(Int, Opt<Time>),
    SetHttpCallRunsAtSleeps(Int, Opt<Time>),
    SetHttpCallRunsAtJournalAt(Int, Vec<Int>, Option<crate::kernel::Entry>),
    RemoveHttpCallRuns(Box<(Int, crate::kernel::HttpCallRun)>),
    SetDead(Vec<crate::kernel::Dead>),
    SetAwake(BTreeMap<Int, crate::kernel::Turn>),
    SetDueNext(BTreeMap<String, Time>),
    SetDueNextAt(String, Option<Time>),
    SetNow(Time),
    SetQueue(Vec<crate::kernel::Queued>),
    SetHttpCallRuns(BTreeMap<Int, crate::kernel::HttpCallRun>),
    SetOrderAt(Id, Option<crate::shop::Order>),
    SetKeysAt(String, Option<Id>),
    SetCardsAt(Id, Option<crate::units::Eur>),
    SetGoodsAt(String, Option<crate::shop::Good>),
    SetGoodsAtStock(String, Int),
    PushPayments,
    SetOrderAtStatus(Id, crate::shop::Status),
    SetOrderAtNote(Id, Opt<String>),
    SetCounters(crate::kernel::Counters),
    PushOutSent,
    PushHttpCame,
    PushHttpSaid,
}

impl Machine {
    /// `kernel.awake[..] = value`
    pub fn set_awake_at(&mut self, k0: Int, value: crate::kernel::Turn) {
        let old = self.kernel.awake.insert(k0, value);
        self.log.push(Undo::SetAwakeAt(k0, old));
    }
    /// `kernel.awake.remove(value)`
    pub fn remove_awake(&mut self, value: Int) {
        let Some(old) = self.kernel.awake.remove_entry(&value) else { return };
        self.log.push(Undo::RemoveAwake(old));
    }
    /// `kernel.http_call_runs[..] = value`
    pub fn set_http_call_runs_at(&mut self, k0: Int, value: crate::kernel::HttpCallRun) {
        let old = self.kernel.http_call_runs.insert(k0, value);
        self.log.push(Undo::SetHttpCallRunsAt(k0, Box::new(old)));
    }
    /// `kernel.counters.starts = value`
    pub fn set_counters_starts(&mut self, value: Int) {
        let old = std::mem::replace(&mut self.kernel.counters.starts, value);
        self.log.push(Undo::SetCountersStarts(old));
    }
    /// `kernel.http_call_runs[..].began = value`
    pub fn set_http_call_runs_at_began(&mut self, k0: Int, value: Opt<Time>) -> R<()> {
        let old = std::mem::replace(
            &mut rt::slot(&mut self.kernel.http_call_runs, &k0)?.began,
            value,
        );
        self.log.push(Undo::SetHttpCallRunsAtBegan(k0, old));
        Ok(())
    }
    /// `kernel.http_call_runs[..].sleeps = value`
    pub fn set_http_call_runs_at_sleeps(&mut self, k0: Int, value: Opt<Time>) -> R<()> {
        let old = std::mem::replace(
            &mut rt::slot(&mut self.kernel.http_call_runs, &k0)?.sleeps,
            value,
        );
        self.log.push(Undo::SetHttpCallRunsAtSleeps(k0, old));
        Ok(())
    }
    /// `kernel.http_call_runs[..].journal[..] = value`
    pub fn set_http_call_runs_at_journal_at(
        &mut self,
        k0: Int,
        k1: Vec<Int>,
        value: crate::kernel::Entry,
    ) -> R<()> {
        let old = rt::slot(&mut self.kernel.http_call_runs, &k0)?
            .journal
            .insert(k1.clone(), value);
        self.log.push(Undo::SetHttpCallRunsAtJournalAt(k0, k1, old));
        Ok(())
    }
    /// `kernel.http_call_runs.remove(value)`
    pub fn remove_http_call_runs(&mut self, value: Int) {
        let Some(old) = self.kernel.http_call_runs.remove_entry(&value) else { return };
        self.log.push(Undo::RemoveHttpCallRuns(Box::new(old)));
    }
    /// `kernel.dead = value`
    pub fn set_dead(&mut self, value: Vec<crate::kernel::Dead>) {
        let old = std::mem::replace(&mut self.kernel.dead, value);
        self.log.push(Undo::SetDead(old));
    }
    /// `kernel.awake = value`
    pub fn set_awake(&mut self, value: BTreeMap<Int, crate::kernel::Turn>) {
        let old = std::mem::replace(&mut self.kernel.awake, value);
        self.log.push(Undo::SetAwake(old));
    }
    /// `kernel.due_next = value`
    pub fn set_due_next(&mut self, value: BTreeMap<String, Time>) {
        let old = std::mem::replace(&mut self.kernel.due_next, value);
        self.log.push(Undo::SetDueNext(old));
    }
    /// `kernel.due_next[..] = value`
    pub fn set_due_next_at(&mut self, k0: String, value: Time) {
        let old = self.kernel.due_next.insert(k0.clone(), value);
        self.log.push(Undo::SetDueNextAt(k0, old));
    }
    /// `kernel.now = value`
    pub fn set_now(&mut self, value: Time) {
        let old = std::mem::replace(&mut self.kernel.now, value);
        self.log.push(Undo::SetNow(old));
    }
    /// `kernel.queue = value`
    pub fn set_queue(&mut self, value: Vec<crate::kernel::Queued>) {
        let old = std::mem::replace(&mut self.kernel.queue, value);
        self.log.push(Undo::SetQueue(old));
    }
    /// `kernel.http_call_runs = value`
    pub fn set_http_call_runs(
        &mut self,
        value: BTreeMap<Int, crate::kernel::HttpCallRun>,
    ) {
        let old = std::mem::replace(&mut self.kernel.http_call_runs, value);
        self.log.push(Undo::SetHttpCallRuns(old));
    }
    /// `shop.Order[..] = value`
    pub fn set_order_at(&mut self, k0: Id, value: crate::shop::Order) {
        let old = self.world.order.insert(k0, value);
        self.log.push(Undo::SetOrderAt(k0, old));
    }
    /// `shop.keys[..] = value`
    pub fn set_keys_at(&mut self, k0: String, value: Id) {
        let old = self.world.keys.insert(k0.clone(), value);
        self.log.push(Undo::SetKeysAt(k0, old));
    }
    /// `shop.cards[..] = value`
    pub fn set_cards_at(&mut self, k0: Id, value: crate::units::Eur) {
        let old = self.world.cards.insert(k0, value);
        self.log.push(Undo::SetCardsAt(k0, old));
    }
    /// `shop.goods[..] = value`
    pub fn set_goods_at(&mut self, k0: String, value: crate::shop::Good) {
        let old = self.world.goods.insert(k0.clone(), value);
        self.log.push(Undo::SetGoodsAt(k0, old));
    }
    /// `shop.goods[..].stock = value`
    pub fn set_goods_at_stock(&mut self, k0: String, value: Int) -> R<()> {
        let old = std::mem::replace(
            &mut rt::slot(&mut self.world.goods, &k0)?.stock,
            value,
        );
        self.log.push(Undo::SetGoodsAtStock(k0, old));
        Ok(())
    }
    /// `shop.payments.push(value)`
    pub fn push_payments(&mut self, value: crate::shop::Payment) {
        self.world.payments.push(value);
        self.log.push(Undo::PushPayments);
    }
    /// `shop.Order[..].status = value`
    pub fn set_order_at_status(&mut self, k0: Id, value: crate::shop::Status) -> R<()> {
        let old = std::mem::replace(
            &mut rt::slot(&mut self.world.order, &k0)?.status,
            value,
        );
        self.log.push(Undo::SetOrderAtStatus(k0, old));
        Ok(())
    }
    /// `shop.Order[..].note = value`
    pub fn set_order_at_note(&mut self, k0: Id, value: Opt<String>) -> R<()> {
        let old = std::mem::replace(
            &mut rt::slot(&mut self.world.order, &k0)?.note,
            value,
        );
        self.log.push(Undo::SetOrderAtNote(k0, old));
        Ok(())
    }
    /// `kernel.counters = value`
    pub fn set_counters(&mut self, value: crate::kernel::Counters) {
        let old = std::mem::replace(&mut self.kernel.counters, value);
        self.log.push(Undo::SetCounters(old));
    }
    /// `out.sent.push(value)`
    pub fn push_out_sent(&mut self, value: String) {
        self.handlers.out.sent.push(value);
        self.log.push(Undo::PushOutSent);
    }
    /// `http.came.push(value)`
    pub fn push_http_came(&mut self, value: crate::http::Call) {
        self.handlers.http.came.push(value);
        self.log.push(Undo::PushHttpCame);
    }
    /// `http.said.push(value)`
    pub fn push_http_said(&mut self, value: crate::http::Reply) {
        self.handlers.http.said.push(value);
        self.log.push(Undo::PushHttpSaid);
    }
}

/// What a call of a rule is about: a value by which a state is kept.
#[derive(Clone, Debug, PartialEq)]
pub enum Thing {
    Of0(Id),
}

impl Program for Machine {
    type World = World;
    type Event = Event;
    type Out = Out;
    type Typed = Typed;
    type Thing = Thing;
    type Undo = Undo;
    const SETS: usize = 4;
    fn start() -> R<Machine> {
        let order = BTreeMap::new();
        let goods = BTreeMap::new();
        let cards = BTreeMap::new();
        let payments = Vec::new();
        let keys = BTreeMap::new();
        let now = Time(0);
        let counters = crate::kernel::Counters {
            commits: 0,
            starts: 0,
            ids: 0,
            seed: 0,
            words: 0,
        };
        let queue = Vec::new();
        let dead = Vec::new();
        let awake = BTreeMap::new();
        let http_call_runs = BTreeMap::new();
        let due_next = rt::map_of(
            vec![
                (
                    String::from("shop.expire every(1min)"),
                    crate::kernel::next_every(Time(0), Time(60000000000_i128))?,
                ),
            ],
        );
        rt::claim(
            crate::conform::map_sku_good(&goods)?,
            "the initial value of shop.goods",
        )?;
        rt::claim(
            crate::conform::map_id_user_decimal_2_with_unit_where3(&cards)?,
            "the initial value of shop.cards",
        )?;
        let begins = Handlers {
            out: PretendOut {
                sent: Vec::<String>::new(),
            },
            http: Answers {
                came: Vec::<crate::http::Call>::new(),
                said: Vec::<crate::http::Reply>::new(),
            },
        };
        Ok(Machine {
            world: World {
                order,
                goods,
                cards,
                payments,
                keys,
            },
            handlers: begins.clone(),
            begins,
            log: rt::undo::Log::default(),
            kernel: Kernel {
                now,
                counters,
                queue,
                dead,
                awake,
                http_call_runs,
                due_next,
            },
            between: Default::default(),
            strand: None,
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
            Undo::SetAwakeAt(k0, old) => {
                rt::undo::entry(&mut self.kernel.awake, k0, old);
            }
            Undo::RemoveAwake(old) => {
                self.kernel.awake.insert(old.0, old.1);
            }
            Undo::SetHttpCallRunsAt(k0, old) => {
                let old = *old;
                rt::undo::entry(&mut self.kernel.http_call_runs, k0, old);
            }
            Undo::SetCountersStarts(old) => {
                self.kernel.counters.starts = old;
            }
            Undo::SetHttpCallRunsAtBegan(k0, old) => {
                rt::slot(&mut self.kernel.http_call_runs, &k0)?.began = old;
            }
            Undo::SetHttpCallRunsAtSleeps(k0, old) => {
                rt::slot(&mut self.kernel.http_call_runs, &k0)?.sleeps = old;
            }
            Undo::SetHttpCallRunsAtJournalAt(k0, k1, old) => {
                rt::undo::entry(
                    &mut rt::slot(&mut self.kernel.http_call_runs, &k0)?.journal,
                    k1,
                    old,
                );
            }
            Undo::RemoveHttpCallRuns(old) => {
                let old = *old;
                self.kernel.http_call_runs.insert(old.0, old.1);
            }
            Undo::SetDead(old) => {
                self.kernel.dead = old;
            }
            Undo::SetAwake(old) => {
                self.kernel.awake = old;
            }
            Undo::SetDueNext(old) => {
                self.kernel.due_next = old;
            }
            Undo::SetDueNextAt(k0, old) => {
                rt::undo::entry(&mut self.kernel.due_next, k0, old);
            }
            Undo::SetNow(old) => {
                self.kernel.now = old;
            }
            Undo::SetQueue(old) => {
                self.kernel.queue = old;
            }
            Undo::SetHttpCallRuns(old) => {
                self.kernel.http_call_runs = old;
            }
            Undo::SetOrderAt(k0, old) => {
                rt::undo::entry(&mut self.world.order, k0, old);
            }
            Undo::SetKeysAt(k0, old) => {
                rt::undo::entry(&mut self.world.keys, k0, old);
            }
            Undo::SetCardsAt(k0, old) => {
                rt::undo::entry(&mut self.world.cards, k0, old);
            }
            Undo::SetGoodsAt(k0, old) => {
                rt::undo::entry(&mut self.world.goods, k0, old);
            }
            Undo::SetGoodsAtStock(k0, old) => {
                rt::slot(&mut self.world.goods, &k0)?.stock = old;
            }
            Undo::PushPayments => {
                self.world.payments.pop();
            }
            Undo::SetOrderAtStatus(k0, old) => {
                rt::slot(&mut self.world.order, &k0)?.status = old;
            }
            Undo::SetOrderAtNote(k0, old) => {
                rt::slot(&mut self.world.order, &k0)?.note = old;
            }
            Undo::SetCounters(old) => {
                self.kernel.counters = old;
            }
            Undo::PushOutSent => {
                self.handlers.out.sent.pop();
            }
            Undo::PushHttpCame => {
                self.handlers.http.came.pop();
            }
            Undo::PushHttpSaid => {
                self.handlers.http.said.pop();
            }
        }
        Ok(())
    }
    fn digest_world(world: &World) {
        rt::digest::value("shop.Order", &world.order);
        rt::digest::value("shop.goods", &world.goods);
        rt::digest::value("shop.cards", &world.cards);
        rt::digest::value("shop.payments", &world.payments);
        rt::digest::value("shop.keys", &world.keys);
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
            order: if !whole && draw.keeps() {
                m.world.order.clone()
            } else {
                {
                    let around = draw.go_under(1);
                    let v = crate::draw::map_id_order_order(m, draw)?;
                    draw.come_from(around);
                    v
                }
            },
            goods: if !whole && draw.keeps() {
                m.world.goods.clone()
            } else {
                crate::draw::map_sku_good(m, draw)?
            },
            cards: if !whole && draw.keeps() {
                m.world.cards.clone()
            } else {
                crate::draw::map_id_user_decimal_2_with_unit_where3(m, draw)?
            },
            payments: if !whole && draw.keeps() {
                m.world.payments.clone()
            } else {
                crate::draw::list_payment(m, draw)?
            },
            keys: if !whole && draw.keeps() {
                m.world.keys.clone()
            } else {
                {
                    let around = draw.go_under(2);
                    let v = crate::draw::map_text_id_user(m, draw)?;
                    draw.come_from(around);
                    v
                }
            },
        })
    }
    fn random_event(&mut self, draw: &mut Draw<'_>, rule: usize) -> R<Event> {
        let m = self;
        match rule {
            0 => {
                draw.looks(&m.world);
                Ok(Event::OrderAdd {
                    owner: match draw.about(0) {
                        Some(Thing::Of0(v)) => v,
                        _ => crate::draw::id_user(m, draw)?,
                    },
                    lines: crate::draw::list_line(m, draw)?,
                    total: crate::draw::decimal_2_with_unit(m, draw)?,
                    until: crate::draw::time(m, draw)?,
                    status: crate::draw::status(m, draw)?,
                    note: {
                        let around = draw.go_under(1);
                        let v = crate::draw::option_text_of_1_to_200(m, draw)?;
                        draw.come_from(around);
                        v
                    },
                })
            }
            1 => {
                draw.looks(&m.world);
                Ok(Event::Invite {
                    money: crate::draw::decimal_2_with_unit_where4(m, draw)?,
                })
            }
            2 => {
                draw.looks(&m.world);
                Ok(Event::Supply {
                    sku: crate::draw::sku(m, draw)?,
                    name: crate::draw::text_of_1_to_80(m, draw)?,
                    price: crate::draw::decimal_2_with_unit_where5(m, draw)?,
                    count: crate::draw::range_1_1000(m, draw)?,
                })
            }
            3 => {
                draw.looks(&m.world);
                Ok(Event::Place {
                    by: match draw.about(0) {
                        Some(Thing::Of0(v)) => v,
                        _ => crate::draw::id_user(m, draw)?,
                    },
                    lines: crate::draw::list_line_where6(m, draw)?,
                    note: {
                        let around = draw.go_under(1);
                        let v = crate::draw::option_text_of_1_to_200(m, draw)?;
                        draw.come_from(around);
                        v
                    },
                })
            }
            4 => {
                draw.looks(&m.world);
                Ok(Event::Pay {
                    by: match draw.about(0) {
                        Some(Thing::Of0(v)) => v,
                        _ => crate::draw::id_user(m, draw)?,
                    },
                    id: crate::draw::id_order(m, draw)?,
                })
            }
            5 => {
                draw.looks(&m.world);
                Ok(Event::Cancel {
                    by: match draw.about(0) {
                        Some(Thing::Of0(v)) => v,
                        _ => crate::draw::id_user(m, draw)?,
                    },
                    id: crate::draw::id_order(m, draw)?,
                })
            }
            8 => {
                draw.looks(&m.world);
                Ok(Event::Remark {
                    by: match draw.about(0) {
                        Some(Thing::Of0(v)) => v,
                        _ => crate::draw::id_user(m, draw)?,
                    },
                    id: crate::draw::id_order(m, draw)?,
                    note: {
                        let around = draw.go_under(1);
                        let v = crate::draw::option_text_of_1_to_200(m, draw)?;
                        draw.come_from(around);
                        v
                    },
                })
            }
            _ => Err(rt::stop("E-GEN", "no law draws a call of this rule")),
        }
    }
    fn rule_of(event: &Event) -> usize {
        match event {
            Event::OrderAdd { .. } => 0,
            Event::Invite { .. } => 1,
            Event::Supply { .. } => 2,
            Event::Place { .. } => 3,
            Event::Pay { .. } => 4,
            Event::Cancel { .. } => 5,
            Event::Expire { .. } => 6,
            Event::BackOnTheShelf { .. } => 7,
            Event::Remark { .. } => 8,
            Event::Secret { .. } => 9,
            Event::Call { .. } => 10,
        }
    }
    fn call(&mut self, event: &Event) -> R<Result<Out, Failure>> {
        Ok(
            match event {
                Event::OrderAdd { owner, lines, total, until, status, note } => {
                    rt::settle(
                            crate::shop::order_add_ends(
                                self,
                                *owner,
                                lines,
                                *total,
                                *until,
                                Some(status.clone()),
                                Some(note.clone()),
                            ),
                        )?
                        .map(Out::IdOrder)
                }
                Event::Invite { money } => {
                    rt::settle(crate::shop::invite(self, Some(*money)))?.map(Out::IdUser)
                }
                Event::Supply { sku, name, price, count } => {
                    rt::settle(crate::shop::supply(self, sku, name, *price, *count))?
                        .map(Out::Unit)
                }
                Event::Place { by, lines, note } => {
                    rt::settle(crate::shop::place(self, *by, lines, Some(note.clone())))?
                        .map(Out::Order)
                }
                Event::Pay { by, id } => {
                    rt::settle(crate::shop::pay(self, *by, *id))?.map(Out::Order)
                }
                Event::Cancel { by, id } => {
                    rt::settle(crate::shop::cancel(self, *by, *id))?.map(Out::Unit)
                }
                Event::Expire {} => rt::settle(crate::shop::expire(self))?.map(Out::Unit),
                Event::BackOnTheShelf { lines } => {
                    rt::settle(crate::shop::back_on_the_shelf(self, lines))?
                        .map(Out::Unit)
                }
                Event::Remark { by, id, note } => {
                    rt::settle(crate::shop::remark(self, *by, *id, note))?.map(Out::Unit)
                }
                Event::Secret {} => rt::settle(crate::http::secret(self))?.map(Out::Text),
                Event::Call { .. } => {
                    return Err(
                        rt::stop("E-RUNTIME", "`http.call` is a task: it is started"),
                    );
                }
            },
        )
    }
    fn things(world: &World, kind: usize) -> Vec<Thing> {
        match kind {
            0 => world.cards.keys().cloned().map(Thing::Of0).collect(),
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
        if !own.contains(&1) {
            let mut left = end.handlers.http.clone();
            left.came.clone_from(&end.begins.http.came);
            agree
                &= rt::program::takes(
                    &mut self.handlers.http,
                    &left,
                    &began.handlers.http,
                );
            if self.handlers.http == left {
                self.begins.http.clone_from(&end.begins.http);
            }
        }
        agree
            &= rt::program::takes(
                &mut self.between.faults,
                &end.between.faults,
                &began.between.faults,
            );
        agree
    }
    fn prepare(&mut self, seed: u64, trace: Option<u64>) {
        self.between.base = seed;
        if let Some(seed) = trace {
            rt::world::trace(self, seed);
        }
    }
    fn go_on(&mut self, from: &Machine) {
        self.world = from.world.clone();
        self.kernel = from.kernel.clone();
        self.between.goes_on = true;
    }
    fn stand(&mut self, world: World) -> R<()> {
        self.world = world;
        Ok(())
    }
    fn lead(&mut self, rng: &mut rt::rng::Rng, event: Event) -> R<()> {
        rt::choice::lead(self, rng, event)
    }
    fn start_trace(&mut self, law: usize) -> R<()> {
        rt::choice::start(self, law)
    }
    fn next(
        &mut self,
        rng: &mut rt::rng::Rng,
        law: usize,
        close: Option<&mut rt::close::Close<Machine>>,
        run: &mut rt::law::Executed<Machine>,
    ) -> Result<bool, rt::runner::Note> {
        rt::choice::next(self, rng, law, close, run)
    }
    fn clock(&self) -> Int {
        self.kernel.now.0
    }
    fn stray(&self, law: usize) -> Option<&'static str> {
        rt::choice::stray(self, law)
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

/// `http.send` of library `http`: in checks, its pretend runs.
pub fn http_send(m: &mut Machine, request: crate::http::Permitted) -> R<()> {
    m.push_http_came(request.call.clone());
    Ok(())
}

/// `http.refuse` of library `http`: in checks, its pretend runs.
pub fn http_refuse(
    _m: &mut Machine,
    _left_out: crate::http::Call,
    _left_out_2: crate::http::Refused,
) -> R<()> {
    Err(rt::fail("Unreachable", vec![]))
}

/// `http.answer` of library `http`: in checks, its pretend runs.
pub fn http_answer(
    m: &mut Machine,
    _request: crate::http::Permitted,
) -> R<crate::http::Reply> {
    let said = m.handlers.http.said.clone();
    Ok(
        match rt::handled(rt::catch(|| Ok(rt::list::last(&said)?.to_owned())))? {
            Some(x) => x,
            None => crate::http::Reply::new(200, None)?,
        },
    )
}

/// `http.calls` of library `http`: in checks, its pretend runs.
pub fn http_calls(m: &mut Machine) -> R<Vec<crate::http::Call>> {
    let came = m.handlers.http.came.clone();
    Ok(came.clone())
}

/// `http.reply` of library `http`: in checks, its pretend runs.
pub fn http_reply(m: &mut Machine, status: Int, body: String) -> R<()> {
    rt::claim(crate::conform::status(&status)?, "argument `status` of `http.reply`")?;
    m.push_http_said(crate::http::Reply::new(status, Some(body.clone()))?);
    Ok(())
}

/// A call of a rule with its arguments, as a trace records it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Event {
    /// `shop.Order.add`
    OrderAdd {
        owner: Id,
        lines: Vec<crate::shop::Line>,
        total: crate::units::Eur,
        until: Time,
        status: crate::shop::Status,
        note: Opt<String>,
    },
    /// `shop.invite`
    Invite { money: crate::units::Eur },
    /// `shop.supply`
    Supply { sku: String, name: String, price: crate::units::Eur, count: Int },
    /// `shop.place`
    Place { by: Id, lines: Vec<crate::shop::Line>, note: Opt<String> },
    /// `shop.pay`
    Pay { by: Id, id: Id },
    /// `shop.cancel`
    Cancel { by: Id, id: Id },
    /// `shop.expire`
    Expire {},
    /// `shop.back_on_the_shelf`
    BackOnTheShelf { lines: Vec<crate::shop::Line> },
    /// `shop.remark`
    Remark { by: Id, id: Id, note: Opt<String> },
    /// `http.secret`
    Secret {},
    /// `http.call`
    Call {
        url: Url,
        method: crate::http::Method,
        body: String,
        headers: BTreeMap<String, String>,
        bearer: Opt<Token>,
        keys: BTreeMap<String, Token>,
        sign: Opt<String>,
        inside: bool,
    },
}

impl Show for Event {
    fn show(&self) -> String {
        match self {
            Event::OrderAdd { owner, lines, total, until, status, note } => {
                rt::show::seq(
                    "shop.Order.add(",
                    [
                        owner.show(),
                        format!("lines: {}", lines.show()),
                        format!("total: {}", total.show()),
                        format!("until: {}", until.show()),
                        format!("status: {}", status.show()),
                        format!("note: {}", note.show()),
                    ]
                        .into_iter(),
                    ")",
                )
            }
            Event::Invite { money } => {
                rt::show::seq("shop.invite(", [money.show()].into_iter(), ")")
            }
            Event::Supply { sku, name, price, count } => {
                rt::show::seq(
                    "shop.supply(",
                    [
                        sku.show(),
                        format!("name: {}", name.show()),
                        format!("price: {}", price.show()),
                        format!("count: {}", count.show()),
                    ]
                        .into_iter(),
                    ")",
                )
            }
            Event::Place { by, lines, note } => {
                rt::show::seq(
                    "shop.place(",
                    [
                        by.show(),
                        format!("lines: {}", lines.show()),
                        format!("note: {}", note.show()),
                    ]
                        .into_iter(),
                    ")",
                )
            }
            Event::Pay { by, id } => {
                rt::show::seq(
                    "shop.pay(",
                    [by.show(), format!("id: {}", id.show())].into_iter(),
                    ")",
                )
            }
            Event::Cancel { by, id } => {
                rt::show::seq(
                    "shop.cancel(",
                    [by.show(), format!("id: {}", id.show())].into_iter(),
                    ")",
                )
            }
            Event::Expire {} => rt::show::seq("shop.expire(", [].into_iter(), ")"),
            Event::BackOnTheShelf { lines } => {
                rt::show::seq("shop.back_on_the_shelf(", [lines.show()].into_iter(), ")")
            }
            Event::Remark { by, id, note } => {
                rt::show::seq(
                    "shop.remark(",
                    [
                        by.show(),
                        format!("id: {}", id.show()),
                        format!("note: {}", note.show()),
                    ]
                        .into_iter(),
                    ")",
                )
            }
            Event::Secret {} => rt::show::seq("http.secret(", [].into_iter(), ")"),
            Event::Call { url, method, body, headers, bearer, keys, sign, inside } => {
                rt::show::seq(
                    "http.call(",
                    [
                        url.show(),
                        format!("method: {}", method.show()),
                        format!("body: {}", body.show()),
                        format!("headers: {}", headers.show()),
                        format!("bearer: {}", bearer.show()),
                        format!("keys: {}", keys.show()),
                        format!("sign: {}", sign.show()),
                        format!("inside: {}", inside.show()),
                    ]
                        .into_iter(),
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
    Text(String),
    IdOrder(Id),
    IdUser(Id),
    Order(crate::shop::Order),
    Reply(crate::http::Reply),
}

impl Show for Out {
    fn show(&self) -> String {
        match self {
            Out::Unit(v) => v.show(),
            Out::Text(v) => v.show(),
            Out::IdOrder(v) => v.show(),
            Out::IdUser(v) => v.show(),
            Out::Order(v) => v.show(),
            Out::Reply(v) => v.show(),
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
