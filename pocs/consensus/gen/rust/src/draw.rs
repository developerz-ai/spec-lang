//! A generator per declared type a property, law or trace draws from: the engine's draws.

use crate::rt::{self, Int, Opt, R};
use crate::machine::Machine;
use crate::machine::Draw;
use std::collections::{BTreeMap, BTreeSet};

/// A value of `List[List[Step]]`.
pub fn list_list_step(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<Vec<Vec<crate::raft::tests::middle::Step>>> {
    let v = {
        let n = draw.open();
        let mut xs = Vec::new();
        for _ in 0..n {
            xs.push(crate::draw::list_step(m, draw)?);
        }
        draw.close();
        xs
    };
    Ok(v)
}

/// A value of `Message`.
pub fn message(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::raft::model::Message> {
    let v = match draw.again(m, |of| &of.message)? {
        Some(mut v) => {
            match draw.other_field(4) {
                Some(0) => {
                    v.from = rt::word::fit::<i64>(crate::draw::server_no(m, draw)?)?;
                }
                Some(1) => v.to = rt::word::fit::<i64>(crate::draw::server_no(m, draw)?)?,
                Some(2) => v.term = crate::draw::term(m, draw)?,
                Some(3) => v.says = crate::draw::says(m, draw)?,
                _ => {}
            }
            v
        }
        None => {
            crate::raft::model::Message {
                from: rt::word::fit::<i64>(crate::draw::server_no(m, draw)?)?,
                to: rt::word::fit::<i64>(crate::draw::server_no(m, draw)?)?,
                term: crate::draw::term(m, draw)?,
                says: crate::draw::says(m, draw)?,
            }
        }
    };
    draw.keep(|seen| {
        seen.of.message.push(v.clone());
    });
    Ok(v)
}

/// A value of `0..=60`.
pub fn range_0_60(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.range_0_60)? {
            Some(v) => v,
            None => draw.range(0, 60),
        };
        if crate::conform::range_0_60(&v)? {
            draw.keep(|seen| {
                seen.of.range_0_60.push(v);
                seen.ints.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `0..=60` found in 400 tries"))
}

/// A value of `0..=3`.
pub fn range_0_3(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.range_0_3)? {
            Some(v) => v,
            None => draw.range(0, 3),
        };
        if crate::conform::range_0_3(&v)? {
            draw.keep(|seen| {
                seen.of.range_0_3.push(v);
                seen.ints.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `0..=3` found in 400 tries"))
}

/// A value of `Text`.
pub fn text(m: &mut Machine, draw: &mut Draw<'_>) -> R<String> {
    let v = match draw.again(m, |of| &of.text)? {
        Some(v) => v,
        None => draw.text(),
    };
    draw.keep(|seen| {
        seen.of.text.push(v.clone());
        seen.texts.push(v.clone());
    });
    Ok(v)
}

/// A value of `World`.
pub fn world(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::raft::cluster::World> {
    let v = match draw.again(m, |of| &of.world)? {
        Some(mut v) => {
            match draw.other_field(4) {
                Some(0) => v.servers = crate::draw::map_server_no_server(m, draw)?,
                Some(1) => v.net = crate::draw::list_message(m, draw)?,
                Some(2) => v.elected = crate::draw::map_term_set_server_no(m, draw)?,
                Some(3) => v.applied = crate::draw::set_applied(m, draw)?,
                _ => {}
            }
            v
        }
        None => {
            crate::raft::cluster::World {
                servers: crate::draw::map_server_no_server(m, draw)?,
                net: crate::draw::list_message(m, draw)?,
                elected: crate::draw::map_term_set_server_no(m, draw)?,
                applied: crate::draw::set_applied(m, draw)?,
            }
        }
    };
    draw.keep(|seen| {
        seen.of.world.push(v.clone());
    });
    Ok(v)
}

/// A value of `ServerNo`.
pub fn server_no(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.server_no)? {
            Some(v) => v,
            None => crate::draw::range_1_5(m, draw)?,
        };
        if crate::conform::server_no(&v)? {
            draw.keep(|seen| {
                seen.of.server_no.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `ServerNo` found in 400 tries"))
}

/// A value of `Server`.
pub fn server(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::raft::model::Server> {
    let v = match draw.again(m, |of| &of.server)? {
        Some(mut v) => {
            match draw.other_field(3) {
                Some(0) => v.kept = crate::draw::kept(m, draw)?,
                Some(1) => v.role = crate::draw::role(m, draw)?,
                Some(2) => v.commit = crate::draw::index(m, draw)?,
                _ => {}
            }
            v
        }
        None => {
            crate::raft::model::Server {
                kept: crate::draw::kept(m, draw)?,
                role: crate::draw::role(m, draw)?,
                commit: crate::draw::index(m, draw)?,
            }
        }
    };
    draw.keep(|seen| {
        seen.of.server.push(v.clone());
    });
    Ok(v)
}

/// A value of `Move`.
pub fn r#move(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::raft::cluster::Move> {
    let v = match draw.again(m, |of| &of.r#move)? {
        Some(v) => v,
        None => {
            match draw.rng.below(7) {
                0 => {
                    crate::raft::cluster::Move::TimeOut {
                        no: crate::draw::server_no(m, draw)?,
                    }
                }
                1 => {
                    crate::raft::cluster::Move::Ask {
                        at: crate::draw::server_no(m, draw)?,
                        value: crate::draw::value(m, draw)?,
                    }
                }
                2 => {
                    crate::raft::cluster::Move::Change {
                        at: crate::draw::server_no(m, draw)?,
                        who: crate::draw::server_no(m, draw)?,
                    }
                }
                3 => {
                    crate::raft::cluster::Move::Beat {
                        at: crate::draw::server_no(m, draw)?,
                    }
                }
                4 => {
                    crate::raft::cluster::Move::Deliver {
                        n: crate::draw::pick(m, draw)?,
                        keep: crate::draw::bool(m, draw)?,
                    }
                }
                5 => {
                    crate::raft::cluster::Move::Lose {
                        n: crate::draw::pick(m, draw)?,
                    }
                }
                _ => {
                    crate::raft::cluster::Move::Restart {
                        no: crate::draw::server_no(m, draw)?,
                    }
                }
            }
        }
    };
    draw.keep(|seen| {
        seen.of.r#move.push(v.clone());
    });
    Ok(v)
}

/// A value of `Arrivals`.
pub fn arrivals(m: &mut Machine, draw: &mut Draw<'_>) -> R<Vec<Int>> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.arrivals)? {
            Some(v) => v,
            None => crate::draw::list_pick_where0(m, draw)?,
        };
        if crate::conform::arrivals(&v)? {
            draw.keep(|seen| {
                seen.of.arrivals.push(v.clone());
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Arrivals` found in 400 tries"))
}

/// A value of `List[Step]`.
pub fn list_step(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<Vec<crate::raft::tests::middle::Step>> {
    let v = {
        let n = draw.open();
        let mut xs = Vec::new();
        for _ in 0..n {
            xs.push(crate::draw::step(m, draw)?);
        }
        draw.close();
        xs
    };
    Ok(v)
}

/// A value of `Term`.
pub fn term(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.term)? {
            Some(v) => v,
            None => crate::draw::int_where1(m, draw)?,
        };
        if crate::conform::term(&v)? {
            draw.keep(|seen| {
                seen.of.term.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Term` found in 400 tries"))
}

/// A value of `Says`.
pub fn says(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::raft::model::Says> {
    let v = match draw.again(m, |of| &of.says)? {
        Some(v) => v,
        None => {
            match draw.rng.below(4) {
                0 => {
                    crate::raft::model::Says::AskVote {
                        last: crate::draw::place(m, draw)?,
                    }
                }
                1 => {
                    crate::raft::model::Says::Vote {
                        yes: crate::draw::bool(m, draw)?,
                    }
                }
                2 => {
                    crate::raft::model::Says::Append {
                        after: crate::draw::place(m, draw)?,
                        entries: crate::draw::list_entry(m, draw)?,
                        commit: crate::draw::index(m, draw)?,
                    }
                }
                _ => {
                    crate::raft::model::Says::Appended {
                        upto: crate::draw::option_index(m, draw)?,
                    }
                }
            }
        }
    };
    draw.keep(|seen| {
        seen.of.says.push(v.clone());
    });
    Ok(v)
}

/// A value of `Map[ServerNo, Server]`.
pub fn map_server_no_server(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<BTreeMap<Int, crate::raft::model::Server>> {
    for _ in 0..rt::draw::TRIES {
        let v = {
            let n = draw.open();
            let mut xs = BTreeMap::new();
            for _ in 0..n {
                let k = crate::draw::server_no(m, draw)?;
                let v = crate::draw::server(m, draw)?;
                xs.insert(k, v);
            }
            draw.close();
            xs
        };
        if crate::conform::map_server_no_server(&v)? {
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Map[ServerNo, Server]` found in 400 tries"))
}

/// A value of `List[Message]`.
pub fn list_message(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<Vec<crate::raft::model::Message>> {
    let v = {
        let n = draw.open();
        let mut xs = Vec::new();
        for _ in 0..n {
            xs.push(crate::draw::message(m, draw)?);
        }
        draw.close();
        xs
    };
    Ok(v)
}

/// A value of `Map[Term, Set[ServerNo]]`.
pub fn map_term_set_server_no(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<BTreeMap<Int, BTreeSet<Int>>> {
    for _ in 0..rt::draw::TRIES {
        let v = {
            let n = draw.open();
            let mut xs = BTreeMap::new();
            for _ in 0..n {
                let k = crate::draw::term(m, draw)?;
                let v = crate::draw::set_server_no(m, draw)?;
                xs.insert(k, v);
            }
            draw.close();
            xs
        };
        if crate::conform::map_term_set_server_no(&v)? {
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Map[Term, Set[ServerNo]]` found in 400 tries"))
}

/// A value of `Set[Applied]`.
pub fn set_applied(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<BTreeSet<crate::raft::cluster::Applied>> {
    let v = {
        let n = draw.open();
        let mut xs = BTreeSet::new();
        for _ in 0..n {
            xs.insert(crate::draw::applied(m, draw)?);
        }
        draw.close();
        xs
    };
    Ok(v)
}

/// A value of `1..=5`.
pub fn range_1_5(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.range_1_5)? {
            Some(v) => v,
            None => draw.range(1, 5),
        };
        if crate::conform::range_1_5(&v)? {
            draw.keep(|seen| {
                seen.of.range_1_5.push(v);
                seen.ints.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `1..=5` found in 400 tries"))
}

/// A value of `Kept`.
pub fn kept(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::raft::model::Kept> {
    let v = match draw.again(m, |of| &of.kept)? {
        Some(mut v) => {
            match draw.other_field(3) {
                Some(0) => v.term = crate::draw::term(m, draw)?,
                Some(1) => v.vote = crate::draw::option_server_no(m, draw)?,
                Some(2) => v.log = crate::draw::list_entry(m, draw)?,
                _ => {}
            }
            v
        }
        None => {
            crate::raft::model::Kept {
                term: crate::draw::term(m, draw)?,
                vote: crate::draw::option_server_no(m, draw)?,
                log: crate::draw::list_entry(m, draw)?,
            }
        }
    };
    draw.keep(|seen| {
        seen.of.kept.push(v.clone());
    });
    Ok(v)
}

/// A value of `Role`.
pub fn role(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::raft::model::Role> {
    let v = match draw.again(m, |of| &of.role)? {
        Some(v) => v,
        None => {
            match draw.rng.below(3) {
                0 => crate::raft::model::Role::Follower,
                1 => {
                    crate::raft::model::Role::Candidate {
                        votes: crate::draw::set_server_no(m, draw)?,
                    }
                }
                _ => {
                    crate::raft::model::Role::Leader {
                        next: crate::draw::map_server_no_index(m, draw)?,
                        held: crate::draw::map_server_no_index(m, draw)?,
                    }
                }
            }
        }
    };
    draw.keep(|seen| {
        seen.of.role.push(v.clone());
    });
    Ok(v)
}

/// A value of `Index`.
pub fn index(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.index)? {
            Some(v) => v,
            None => crate::draw::int_where2(m, draw)?,
        };
        if crate::conform::index(&v)? {
            draw.keep(|seen| {
                seen.of.index.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Index` found in 400 tries"))
}

/// A value of `Value`.
pub fn value(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.value)? {
            Some(v) => v,
            None => crate::draw::range_0_9(m, draw)?,
        };
        if crate::conform::value(&v)? {
            draw.keep(|seen| {
                seen.of.value.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Value` found in 400 tries"))
}

/// A value of `Pick`.
pub fn pick(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.pick)? {
            Some(v) => v,
            None => crate::draw::range_0_99(m, draw)?,
        };
        if crate::conform::pick(&v)? {
            draw.keep(|seen| {
                seen.of.pick.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Pick` found in 400 tries"))
}

/// A value of `Bool`.
pub fn bool(_m: &mut Machine, draw: &mut Draw<'_>) -> R<bool> {
    Ok(draw.rng.chance(1, 2))
}

/// A value of `List[Pick] where self.size <= 3`.
pub fn list_pick_where0(m: &mut Machine, draw: &mut Draw<'_>) -> R<Vec<Int>> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.list_pick_where0)? {
            Some(v) => v,
            None => crate::draw::list_pick(m, draw)?,
        };
        if crate::conform::list_pick_where0(&v)? {
            draw.keep(|seen| {
                seen.of.list_pick_where0.push(v.clone());
            });
            return Ok(v);
        }
    }
    Err(
        rt::stop(
            "E-GEN",
            "no value of `List[Pick] where self.size <= 3` found in 400 tries",
        ),
    )
}

/// A value of `Step`.
pub fn step(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<crate::raft::tests::middle::Step> {
    let v = match draw.again(m, |of| &of.step)? {
        Some(mut v) => {
            match draw.other_field(2) {
                Some(0) => v.what = crate::draw::r#move(m, draw)?,
                Some(1) => v.arrivals = crate::draw::list_pick(m, draw)?,
                _ => {}
            }
            v
        }
        None => {
            crate::raft::tests::middle::Step {
                what: crate::draw::r#move(m, draw)?,
                arrivals: crate::draw::list_pick(m, draw)?,
            }
        }
    };
    draw.keep(|seen| {
        seen.of.step.push(v.clone());
    });
    Ok(v)
}

/// A value of `Int where self >= 0`.
pub fn int_where1(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.int_where1)? {
            Some(v) => v,
            None => crate::draw::int(m, draw)?,
        };
        if crate::conform::int_where1(&v)? {
            draw.keep(|seen| {
                seen.of.int_where1.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Int where self >= 0` found in 400 tries"))
}

/// A value of `Place`.
pub fn place(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::raft::model::Place> {
    let v = match draw.again(m, |of| &of.place)? {
        Some(mut v) => {
            match draw.other_field(2) {
                Some(0) => v.term = crate::draw::term(m, draw)?,
                Some(1) => v.index = crate::draw::index(m, draw)?,
                _ => {}
            }
            v
        }
        None => {
            crate::raft::model::Place {
                term: crate::draw::term(m, draw)?,
                index: crate::draw::index(m, draw)?,
            }
        }
    };
    draw.keep(|seen| {
        seen.of.place.push(v.clone());
    });
    Ok(v)
}

/// A value of `List[Entry]`.
pub fn list_entry(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<Vec<crate::raft::model::Entry>> {
    let v = {
        let n = draw.open();
        let mut xs = Vec::new();
        for _ in 0..n {
            xs.push(crate::draw::entry(m, draw)?);
        }
        draw.close();
        xs
    };
    Ok(v)
}

/// A value of `Option[Index]`.
pub fn option_index(m: &mut Machine, draw: &mut Draw<'_>) -> R<Opt<Int>> {
    for _ in 0..rt::draw::TRIES {
        let v = {
            if draw.rng.chance(1, 3) {
                Opt::None
            } else {
                Opt::Some(crate::draw::index(m, draw)?)
            }
        };
        if crate::conform::option_index(&v)? {
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Option[Index]` found in 400 tries"))
}

/// A value of `Set[ServerNo]`.
pub fn set_server_no(m: &mut Machine, draw: &mut Draw<'_>) -> R<BTreeSet<Int>> {
    for _ in 0..rt::draw::TRIES {
        let v = {
            let n = draw.open();
            let mut xs = BTreeSet::new();
            for _ in 0..n {
                xs.insert(crate::draw::server_no(m, draw)?);
            }
            draw.close();
            xs
        };
        if crate::conform::set_server_no(&v)? {
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Set[ServerNo]` found in 400 tries"))
}

/// A value of `Applied`.
pub fn applied(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<crate::raft::cluster::Applied> {
    let v = match draw.again(m, |of| &of.applied)? {
        Some(mut v) => {
            match draw.other_field(3) {
                Some(0) => v.index = crate::draw::index(m, draw)?,
                Some(1) => v.entry = crate::draw::entry(m, draw)?,
                Some(2) => v.in_term = crate::draw::term(m, draw)?,
                _ => {}
            }
            v
        }
        None => {
            crate::raft::cluster::Applied {
                index: crate::draw::index(m, draw)?,
                entry: crate::draw::entry(m, draw)?,
                in_term: crate::draw::term(m, draw)?,
            }
        }
    };
    draw.keep(|seen| {
        seen.of.applied.push(v.clone());
    });
    Ok(v)
}

/// A value of `Option[ServerNo]`.
pub fn option_server_no(m: &mut Machine, draw: &mut Draw<'_>) -> R<Opt<Int>> {
    for _ in 0..rt::draw::TRIES {
        let v = {
            if draw.rng.chance(1, 3) {
                Opt::None
            } else {
                Opt::Some(crate::draw::server_no(m, draw)?)
            }
        };
        if crate::conform::option_server_no(&v)? {
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Option[ServerNo]` found in 400 tries"))
}

/// A value of `Map[ServerNo, Index]`.
pub fn map_server_no_index(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<BTreeMap<Int, Int>> {
    for _ in 0..rt::draw::TRIES {
        let v = {
            let n = draw.open();
            let mut xs = BTreeMap::new();
            for _ in 0..n {
                let k = crate::draw::server_no(m, draw)?;
                let v = crate::draw::index(m, draw)?;
                xs.insert(k, v);
            }
            draw.close();
            xs
        };
        if crate::conform::map_server_no_index(&v)? {
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Map[ServerNo, Index]` found in 400 tries"))
}

/// A value of `Int where self >= 0`.
pub fn int_where2(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.int_where2)? {
            Some(v) => v,
            None => crate::draw::int(m, draw)?,
        };
        if crate::conform::int_where2(&v)? {
            draw.keep(|seen| {
                seen.of.int_where2.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Int where self >= 0` found in 400 tries"))
}

/// A value of `0..=9`.
pub fn range_0_9(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.range_0_9)? {
            Some(v) => v,
            None => draw.range(0, 9),
        };
        if crate::conform::range_0_9(&v)? {
            draw.keep(|seen| {
                seen.of.range_0_9.push(v);
                seen.ints.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `0..=9` found in 400 tries"))
}

/// A value of `0..=99`.
pub fn range_0_99(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.range_0_99)? {
            Some(v) => v,
            None => draw.range(0, 99),
        };
        if crate::conform::range_0_99(&v)? {
            draw.keep(|seen| {
                seen.of.range_0_99.push(v);
                seen.ints.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `0..=99` found in 400 tries"))
}

/// A value of `List[Pick]`.
pub fn list_pick(m: &mut Machine, draw: &mut Draw<'_>) -> R<Vec<Int>> {
    for _ in 0..rt::draw::TRIES {
        let v = {
            let n = draw.open();
            let mut xs = Vec::new();
            for _ in 0..n {
                xs.push(crate::draw::pick(m, draw)?);
            }
            draw.close();
            xs
        };
        if crate::conform::list_pick(&v)? {
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `List[Pick]` found in 400 tries"))
}

/// A value of `Int`.
pub fn int(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    let v = match draw.again(m, |of| &of.int)? {
        Some(v) => v,
        None => draw.int(),
    };
    draw.keep(|seen| {
        seen.of.int.push(v);
        seen.ints.push(v);
    });
    Ok(v)
}

/// A value of `Entry`.
pub fn entry(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::raft::model::Entry> {
    let v = match draw.again(m, |of| &of.entry)? {
        Some(mut v) => {
            match draw.other_field(2) {
                Some(0) => v.term = crate::draw::term(m, draw)?,
                Some(1) => v.what = crate::draw::what(m, draw)?,
                _ => {}
            }
            v
        }
        None => {
            crate::raft::model::Entry {
                term: crate::draw::term(m, draw)?,
                what: crate::draw::what(m, draw)?,
            }
        }
    };
    draw.keep(|seen| {
        seen.of.entry.push(v.clone());
    });
    Ok(v)
}

/// A value of `What`.
pub fn what(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::raft::model::What> {
    let v = match draw.again(m, |of| &of.what)? {
        Some(v) => v,
        None => {
            match draw.rng.below(2) {
                0 => {
                    crate::raft::model::What::Put {
                        value: crate::draw::value(m, draw)?,
                    }
                }
                _ => {
                    crate::raft::model::What::Cluster {
                        of: crate::draw::members(m, draw)?,
                    }
                }
            }
        }
    };
    draw.keep(|seen| {
        seen.of.what.push(v.clone());
    });
    Ok(v)
}

/// A value of `Members`.
pub fn members(m: &mut Machine, draw: &mut Draw<'_>) -> R<BTreeSet<Int>> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.members)? {
            Some(v) => v,
            None => crate::draw::set_server_no_where3(m, draw)?,
        };
        if crate::conform::members(&v)? {
            draw.keep(|seen| {
                seen.of.members.push(v.clone());
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Members` found in 400 tries"))
}

/// A value of `Set[ServerNo] where self.size > 0`.
pub fn set_server_no_where3(m: &mut Machine, draw: &mut Draw<'_>) -> R<BTreeSet<Int>> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.set_server_no_where3)? {
            Some(v) => v,
            None => crate::draw::set_server_no(m, draw)?,
        };
        if crate::conform::set_server_no_where3(&v)? {
            draw.keep(|seen| {
                seen.of.set_server_no_where3.push(v.clone());
            });
            return Ok(v);
        }
    }
    Err(
        rt::stop(
            "E-GEN",
            "no value of `Set[ServerNo] where self.size > 0` found in 400 tries",
        ),
    )
}
