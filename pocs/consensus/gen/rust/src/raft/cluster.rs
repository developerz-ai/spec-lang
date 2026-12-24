//! Module `raft.cluster`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R, Range, Show};
use crate::machine::Machine;
use std::collections::{BTreeMap, BTreeSet};

/// any number means one of the messages under way, so every draw is a message
///
/// Type `raft.cluster.Pick`, `raft/cluster.slg:16`.
/// Checked against `0..=99` wherever a value of it is given.
pub type Pick = Int;

/// messages are late, overtaken, lost or delivered twice, and a server stops at any time and comes back (§2, §5.1)
///
/// Sum `raft.cluster.Move`, `raft/cluster.slg:19`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Move {
    TimeOut { no: Int },
    Ask { at: Int, value: Int },
    Change { at: Int, who: Int },
    Beat { at: Int },
    Deliver { n: Int, keep: bool },
    Lose { n: Int },
    Restart { no: Int },
}

impl Show for Move {
    fn show(&self) -> String {
        match self {
            Move::TimeOut { no } => rt::show::record("TimeOut", &[("no", no.show())]),
            Move::Ask { at, value } => {
                rt::show::record("Ask", &[("at", at.show()), ("value", value.show())])
            }
            Move::Change { at, who } => {
                rt::show::record("Change", &[("at", at.show()), ("who", who.show())])
            }
            Move::Beat { at } => rt::show::record("Beat", &[("at", at.show())]),
            Move::Deliver { n, keep } => {
                rt::show::record("Deliver", &[("n", n.show()), ("keep", keep.show())])
            }
            Move::Lose { n } => rt::show::record("Lose", &[("n", n.show())]),
            Move::Restart { no } => rt::show::record("Restart", &[("no", no.show())]),
        }
    }
}

impl Move {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new_time_out(no: Int) -> R<Self> {
        rt::claim(crate::conform::server_no(&no)?, "field `no`")?;
        Ok(Move::TimeOut { no })
    }
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new_ask(at: Int, value: Int) -> R<Self> {
        rt::claim(crate::conform::server_no(&at)?, "field `at`")?;
        rt::claim(crate::conform::value(&value)?, "field `value`")?;
        Ok(Move::Ask { at, value })
    }
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new_change(at: Int, who: Int) -> R<Self> {
        rt::claim(crate::conform::server_no(&at)?, "field `at`")?;
        rt::claim(crate::conform::server_no(&who)?, "field `who`")?;
        Ok(Move::Change { at, who })
    }
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new_beat(at: Int) -> R<Self> {
        rt::claim(crate::conform::server_no(&at)?, "field `at`")?;
        Ok(Move::Beat { at })
    }
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new_deliver(n: Int, keep: bool) -> R<Self> {
        rt::claim(crate::conform::pick(&n)?, "field `n`")?;
        Ok(Move::Deliver { n, keep })
    }
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new_lose(n: Int) -> R<Self> {
        rt::claim(crate::conform::pick(&n)?, "field `n`")?;
        Ok(Move::Lose { n })
    }
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new_restart(no: Int) -> R<Self> {
        rt::claim(crate::conform::server_no(&no)?, "field `no`")?;
        Ok(Move::Restart { no })
    }
}

/// what a server gave its state machine, and the term it was in
///
/// Record `raft.cluster.Applied`, `raft/cluster.slg:29`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Applied {
    pub index: Int,
    pub entry: crate::raft::model::Entry,
    pub in_term: Int,
}

impl Show for Applied {
    fn show(&self) -> String {
        rt::show::record(
            "Applied",
            &[
                ("index", self.index.show()),
                ("entry", self.entry.show()),
                ("in_term", self.in_term.show()),
            ],
        )
    }
}

impl Applied {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(index: Int, entry: crate::raft::model::Entry, in_term: Int) -> R<Self> {
        rt::claim(crate::conform::index(&index)?, "field `index`")?;
        rt::claim(crate::conform::term(&in_term)?, "field `in_term`")?;
        Ok(Applied { index, entry, in_term })
    }
}

/// `net` is sent and not yet delivered; `elected` and `applied` are history, which only laws read
///
/// Record `raft.cluster.World`, `raft/cluster.slg:32`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct World {
    pub servers: BTreeMap<Int, crate::raft::model::Server>,
    pub net: Vec<crate::raft::model::Message>,
    pub elected: BTreeMap<Int, BTreeSet<Int>>,
    pub applied: BTreeSet<Applied>,
}

impl Show for World {
    fn show(&self) -> String {
        rt::show::record(
            "World",
            &[
                ("servers", self.servers.show()),
                ("net", self.net.show()),
                ("elected", self.elected.show()),
                ("applied", self.applied.show()),
            ],
        )
    }
}

impl World {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(
        servers: BTreeMap<Int, crate::raft::model::Server>,
        net: Option<Vec<crate::raft::model::Message>>,
        elected: Option<BTreeMap<Int, BTreeSet<Int>>>,
        applied: Option<BTreeSet<Applied>>,
    ) -> R<Self> {
        rt::claim(crate::conform::map_server_no_server(&servers)?, "field `servers`")?;
        let net = net.unwrap_or_default();
        let elected = elected.unwrap_or_default();
        rt::claim(crate::conform::map_term_set_server_no(&elected)?, "field `elected`")?;
        let applied = applied.unwrap_or_default();
        Ok(World {
            servers,
            net,
            elected,
            applied,
        })
    }
}

/// few, so that what one server knows and the others do not lasts for a while
///
/// Type `raft.cluster.Arrivals`, `raft/cluster.slg:106`.
/// Checked against `List[Pick] where self.size <= 3` wherever a value of it is given.
pub type Arrivals = Vec<Int>;

/// The claim `self.size <= 3`.
pub fn arrivals_holds(self_: &[Int]) -> R<bool> {
    Ok(rt::int::count(self_.len()) <= 3)
}

/// Constant `raft.cluster.START`, `raft/cluster.slg:102`.
pub fn start() -> R<&'static World> {
    static KEPT: std::sync::OnceLock<World> = std::sync::OnceLock::new();
    rt::memo::once(&KEPT, || { founded(crate::raft::server::founders()?) })
}

/// Fn `raft.cluster.founded`, `raft/cluster.slg:40`.
pub fn founded(by: &BTreeSet<Int>) -> R<World> {
    rt::claim(crate::conform::members(by)?, "argument `by` of raft.cluster.founded")?;
    let mut servers: BTreeMap<Int, crate::raft::model::Server> = BTreeMap::<
        Int,
        crate::raft::model::Server,
    >::new();
    rt::claim(crate::conform::map_server_no_server(&servers)?, "`servers`")?;
    for n in (Range {
        lo: 1,
        hi: 5,
        inclusive: true,
    })
        .list()?
    {
        let tmp1 = crate::raft::server::fresh(by)?;
        rt::claim(crate::conform::server_no(&n)?, "a write to servers")?;
        servers.insert(n, tmp1);
    }
    World::new(servers, None, None, None)
}

/// a move that is not possible changes nothing; otherwise one server is as it leaves it, what that server says is under way, and history notes who led and what was applied
///
/// Fn `raft.cluster.after`, `raft/cluster.slg:46`.
pub fn after(w: &World, r#move: &Move) -> R<World> {
    let mut net: Vec<crate::raft::model::Message> = w.net.clone();
    let mut no: Int = 1;
    rt::claim(crate::conform::server_no(&no)?, "`no`")?;
    let mut turn: crate::raft::server::Turn = crate::raft::server::Turn::new(
        rt::list::map_at(&w.servers, &no)?.to_owned(),
        None,
    )?;
    match r#move {
        Move::TimeOut { no: n, .. } => {
            no = *n;
            turn = crate::raft::server::time_out(
                no,
                rt::list::map_at(&w.servers, &no)?,
            )?;
        }
        Move::Ask { at, value, .. } => {
            no = led(&w.servers, *at)?;
            turn = crate::raft::server::append(
                no,
                rt::list::map_at(&w.servers, &no)?,
                &crate::raft::model::What::new_put(*value)?,
            )?;
        }
        Move::Change { at, who, .. } => {
            no = led(&w.servers, *at)?;
            turn = crate::raft::server::change(
                no,
                rt::list::map_at(&w.servers, &no)?,
                *who,
            )?;
        }
        Move::Beat { at, .. } => {
            no = led(&w.servers, *at)?;
            turn = crate::raft::server::Turn::new(
                rt::list::map_at(&w.servers, &no)?.to_owned(),
                Some(crate::raft::server::beat(no, rt::list::map_at(&w.servers, &no)?)?),
            )?;
        }
        Move::Deliver { n, keep, .. } => {
            if rt::int::count(net.len()) > 0 {
                let m_: crate::raft::model::Message = rt::list::at(
                        &net,
                        rt::int::modulo(*n, rt::int::count(net.len()))?,
                    )?
                    .to_owned();
                if !*keep {
                    let tmp9 = rt::int::modulo(*n, rt::int::count(net.len()))?;
                    let tmp10 = net.clone();
                    let tmp11 = rt::list::remove(&tmp10, tmp9)?;
                    net = tmp11;
                }
                no = Int::from(m_.to);
                turn = crate::raft::server::hear(
                    no,
                    rt::list::map_at(&w.servers, &no)?,
                    &m_,
                )?;
            }
        }
        Move::Lose { n, .. } => {
            if rt::int::count(net.len()) > 0 {
                let tmp13 = rt::int::modulo(*n, rt::int::count(net.len()))?;
                let tmp14 = net.clone();
                let tmp15 = rt::list::remove(&tmp14, tmp13)?;
                net = tmp15;
            }
        }
        Move::Restart { no: n, .. } => {
            no = *n;
            turn = crate::raft::server::Turn::new(
                crate::raft::server::restart(rt::list::map_at(&w.servers, &no)?)?,
                None,
            )?;
        }
    };
    let now: crate::raft::model::Server = turn.now.clone();
    let term: Int = now.kept.term;
    let mut servers: BTreeMap<Int, crate::raft::model::Server> = w.servers.clone();
    servers.insert(no, now.clone());
    let mut elected: BTreeMap<Int, BTreeSet<Int>> = w.elected.clone();
    if crate::raft::server::leads(&now)? {
        elected
            .insert(
                term,
                rt::list::union(
                    &elected.get(&term).cloned().unwrap_or_default(),
                    &BTreeSet::from([no]),
                ),
            );
    }
    let mut applied: BTreeSet<Applied> = w.applied.clone();
    for i in (Range {
        lo: rt::int::add(rt::list::map_at(&w.servers, &no)?.commit, 1)?,
        hi: now.commit,
        inclusive: true,
    })
        .list()?
    {
        applied
            .insert(Applied::new(i, rt::list::at(&now.kept.log, i)?.to_owned(), term)?);
    }
    World::new(
        servers,
        Some(rt::list::concat(&net, &turn.says)),
        Some(elected),
        Some(applied),
    )
}

/// whoever does not lead sends a client on to one that does (§5.1); of several leaders, each may be the one it finds
///
/// Fn `raft.cluster.led`, `raft/cluster.slg:98`.
pub fn led(servers: &BTreeMap<Int, crate::raft::model::Server>, near: Int) -> R<Int> {
    Ok(
        match rt::handled(
            rt::catch(|| rt::list::find(
                &rt::list::map(
                    &(Range {
                        lo: 0,
                        hi: 4,
                        inclusive: true,
                    })
                        .list()?,
                    |&i: &Int| -> R<Int> { Ok(rt::int::modulo((near - 1) + i, 5)? + 1) },
                )?,
                |&no: &Int| -> R<bool> {
                    crate::raft::server::leads(rt::list::map_at(servers, &no)?)
                },
            )),
        )? {
            Some(Opt::Some(x)) => x,
            _ => near,
        },
    )
}

/// one thing happens, and then some of what is under way arrives: most of what happens to servers is messages
///
/// Rule `raft.cluster.happens`, `raft/cluster.slg:109`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn happens(
    m: &mut Machine,
    what: &Move,
    arrivals: &[Int],
) -> R<Vec<crate::raft::model::Message>> {
    rt::undo::atomic(
        m,
        |m| {
            rt::claim(
                crate::conform::arrivals(arrivals)?,
                "argument `arrivals` of raft.cluster.happens",
            )?;
            let mut heard: Vec<crate::raft::model::Message> = Vec::<
                crate::raft::model::Message,
            >::new();
            let mut now: World = after(&m.world.world, what)?;
            for &n in arrivals {
                if rt::int::count(now.net.len()) > 0 {
                    heard
                        .push(
                            rt::list::at(
                                    &now.net,
                                    rt::int::modulo(n, rt::int::count(now.net.len()))?,
                                )?
                                .to_owned(),
                        );
                    now = after(&now, &Move::new_deliver(n, false)?)?;
                }
            }
            m.set_world(now.clone());
            m.set_seen(now.show());
            Ok(heard)
        },
    )
}

/// the laws speak of worlds that a history leads to, so no trace starts in any other
///
/// Law `raft.cluster.every_world_was_come_to`, `raft/cluster.slg:129`.
pub fn every_world_was_come_to(_m: &mut Machine, t: crate::machine::Trace) -> R<bool> {
    rt::list::all(
        &t.states,
        |w: &crate::machine::Moment| -> R<bool> { Ok(w.seen == w.world.show()) },
    )
}
