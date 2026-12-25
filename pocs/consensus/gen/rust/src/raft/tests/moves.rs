//! Module `raft.tests.moves`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, R, Range};
use crate::machine::Machine;
use std::collections::BTreeSet;

/// `no` leads in term 1, and all that was said is heard
///
/// Fn `raft.tests.moves.led_by`, `raft/tests/moves.slg:16`.
pub fn led_by(no: Int) -> R<crate::raft::cluster::World> {
    let asked: crate::raft::cluster::World = crate::raft::cluster::after(
        crate::raft::cluster::start()?,
        &crate::raft::cluster::Move::new_time_out(no)?,
    )?;
    rt::list::fold(
        &rt::list::filter(&[1, 2, 3], |&it: &Int| -> R<bool> { Ok(it != no) })?,
        asked,
        |w: crate::raft::cluster::World, &n: &Int| -> R<crate::raft::cluster::World> {
            crate::raft::tests::histories::talk(&w, no, n)
        },
    )
}

/// Fn `raft.tests.moves.longer_at`, `raft/tests/moves.slg:49`.
pub fn longer_at(w: &crate::raft::cluster::World, near: Int) -> R<Vec<Int>> {
    let result: Vec<Int> = {
        let next: crate::raft::cluster::World = crate::raft::cluster::after(
            w,
            &crate::raft::cluster::Move::new_ask(near, 7)?,
        )?;
        rt::list::filter(
            &w.servers.keys().cloned().collect::<Vec<_>>(),
            |&n: &Int| -> R<bool> {
                Ok(
                    rt::int::count(rt::list::map_at(&next.servers, &n)?.kept.log.len())
                        > rt::int::count(
                            rt::list::map_at(&w.servers, &n)?.kept.log.len(),
                        ),
                )
            },
        )?
    };
    rt::claim(
        crate::conform::list_server_no(&result)?,
        "the result of raft.tests.moves.longer_at",
    )?;
    Ok(result)
}

/// Test `raft.tests.moves.a_message_arrives_once_or_twice_or_never`, `raft/tests/moves.slg:22`.
pub fn a_message_arrives_once_or_twice_or_never(_m: &mut Machine) -> R<()> {
    let asked: crate::raft::cluster::World = crate::raft::cluster::after(
        crate::raft::cluster::start()?,
        &crate::raft::cluster::Move::new_time_out(1)?,
    )?;
    rt::assert(
        rt::list::map(
            &asked.net,
            |it: &crate::raft::model::Message| -> R<Int> { Ok(Int::from(it.to)) },
        )? == vec![2, 3],
    )?;
    rt::assert(
        rt::list::map(
            &crate::raft::cluster::after(
                    &asked,
                    &crate::raft::cluster::Move::new_lose(0)?,
                )?
                .net,
            |it: &crate::raft::model::Message| -> R<Int> { Ok(Int::from(it.to)) },
        )? == vec![3],
    )?;
    rt::assert(
        rt::list::map(
            &crate::raft::cluster::after(
                    &asked,
                    &crate::raft::cluster::Move::new_lose(3)?,
                )?
                .net,
            |it: &crate::raft::model::Message| -> R<Int> { Ok(Int::from(it.to)) },
        )? == vec![2],
    )?;
    rt::assert(
        crate::raft::cluster::after(
                &crate::raft::cluster::after(
                    &asked,
                    &crate::raft::cluster::Move::new_lose(0)?,
                )?,
                &crate::raft::cluster::Move::new_lose(0)?,
            )?
            .net == Vec::<crate::raft::model::Message>::new(),
    )?;
    rt::assert(
        rt::list::map(
            &crate::raft::cluster::after(
                    &asked,
                    &crate::raft::cluster::Move::new_deliver(0, false)?,
                )?
                .net,
            |it: &crate::raft::model::Message| -> R<Int> { Ok(Int::from(it.to)) },
        )? == vec![3, 1],
    )?;
    rt::assert(
        rt::list::map(
            &crate::raft::cluster::after(
                    &asked,
                    &crate::raft::cluster::Move::new_deliver(0, true)?,
                )?
                .net,
            |it: &crate::raft::model::Message| -> R<Int> { Ok(Int::from(it.to)) },
        )? == vec![2, 3, 1],
    )?;
    rt::assert(
        crate::raft::cluster::after(
            crate::raft::cluster::start()?,
            &crate::raft::cluster::Move::new_lose(7)?,
        )? == *crate::raft::cluster::start()?
            && crate::raft::cluster::after(
                crate::raft::cluster::start()?,
                &crate::raft::cluster::Move::new_deliver(7, true)?,
            )? == *crate::raft::cluster::start()?,
    )?;
    Ok(())
}

/// a client that comes to any server comes to the one that leads (§5.1)
///
/// Test `raft.tests.moves.whoever_leads_is_found`, `raft/tests/moves.slg:34`.
pub fn whoever_leads_is_found(_m: &mut Machine) -> R<()> {
    for no in (Range {
        lo: 1,
        hi: 3,
        inclusive: true,
    })
        .list()?
    {
        let w: crate::raft::cluster::World = led_by(no)?;
        for near in (Range {
            lo: 1,
            hi: 5,
            inclusive: true,
        })
            .list()?
        {
            let asked: crate::raft::cluster::World = crate::raft::cluster::after(
                &w,
                &crate::raft::cluster::Move::new_ask(near, 7)?,
            )?;
            rt::assert(
                rt::int::count(rt::list::map_at(&asked.servers, &no)?.kept.log.len())
                    == 2,
            )?;
            rt::assert(
                rt::int::count(
                    crate::raft::cluster::after(
                            &w,
                            &crate::raft::cluster::Move::new_beat(near)?,
                        )?
                        .net
                        .len(),
                ) == 2,
            )?;
            let settled: crate::raft::cluster::World = crate::raft::tests::histories::talk(
                &asked,
                no,
                rt::int::modulo(no, 3)? + 1,
            )?;
            let more: Vec<crate::raft::model::Entry> = rt::list::map_at(
                    &crate::raft::cluster::after(
                            &settled,
                            &crate::raft::cluster::Move::new_change(near, 4)?,
                        )?
                        .servers,
                    &no,
                )?
                .to_owned()
                .kept
                .log;
            rt::assert(rt::int::count(more.len()) == 3)?;
        }
    }
    Ok(())
}

/// of two that lead, a client may be sent to either: to the next one, from where it asks
///
/// Test `raft.tests.moves.of_two_leaders_the_next_is_found`, `raft/tests/moves.slg:54`.
pub fn of_two_leaders_the_next_is_found(_m: &mut Machine) -> R<()> {
    let two: crate::raft::cluster::World = crate::raft::tests::histories::two_leaders_apart()?;
    rt::assert(
        rt::list::map(
            &(Range {
                lo: 1,
                hi: 5,
                inclusive: true,
            })
                .list()?,
            |&near: &Int| -> R<Vec<Int>> { longer_at(&two, near) },
        )? == vec![vec![1], vec![2], vec![1], vec![1], vec![1]],
    )?;
    Ok(())
}

/// Test `raft.tests.moves.a_server_that_stops_is_the_one_named`, `raft/tests/moves.slg:60`.
pub fn a_server_that_stops_is_the_one_named(_m: &mut Machine) -> R<()> {
    let w: crate::raft::cluster::World = crate::raft::cluster::after(
        &led_by(2)?,
        &crate::raft::cluster::Move::new_restart(2)?,
    )?;
    rt::assert(
        !crate::raft::server::leads(rt::list::map_at(&w.servers, &2)?)?
            && rt::list::map_at(&w.servers, &2)?.kept
                == rt::list::map_at(&led_by(2)?.servers, &2)?.to_owned().kept,
    )?;
    Ok(())
}

/// what is committed is applied, by each server when it hears of it: without this the last two laws of figure 3 speak of nothing
///
/// Test `raft.tests.moves.what_is_committed_is_applied`, `raft/tests/moves.slg:65`.
pub fn what_is_committed_is_applied(_m: &mut Machine) -> R<()> {
    let w: crate::raft::cluster::World = led_by(1)?;
    rt::assert(rt::int::count(w.applied.len()) == 0)?;
    let two: crate::raft::cluster::World = crate::raft::cluster::after(
        &crate::raft::cluster::after(&w, &crate::raft::cluster::Move::new_ask(1, 7)?)?,
        &crate::raft::cluster::Move::new_ask(1, 8)?,
    )?;
    let known: crate::raft::cluster::World = crate::raft::tests::histories::talk(
        &two,
        1,
        2,
    )?;
    let first: crate::raft::cluster::Applied = crate::raft::cluster::Applied::new(
        1,
        crate::raft::model::Entry::new(1, crate::raft::model::What::new_put(7)?)?,
        1,
    )?;
    let second: crate::raft::cluster::Applied = crate::raft::cluster::Applied::new(
        2,
        crate::raft::model::Entry::new(1, crate::raft::model::What::new_put(8)?)?,
        1,
    )?;
    rt::assert(known.applied == BTreeSet::from([first.clone(), second.clone()]))?;
    Ok(())
}

/// one thing happens and then the messages named arrive; when none is under way, none does
///
/// Test `raft.tests.moves.what_arrives_is_heard`, `raft/tests/moves.slg:76`.
pub fn what_arrives_is_heard(m: &mut Machine) -> R<()> {
    let heard: Vec<crate::raft::model::Message> = crate::raft::cluster::happens(
        m,
        &crate::raft::cluster::Move::new_time_out(1)?,
        &[0, 0],
    )?;
    rt::assert(
        rt::list::map(
            &heard,
            |it: &crate::raft::model::Message| -> R<Int> { Ok(Int::from(it.to)) },
        )? == vec![2, 3],
    )?;
    rt::assert(
        m.world.world
            == crate::raft::tests::histories::play(
                crate::raft::cluster::start()?,
                &[
                    crate::raft::cluster::Move::new_time_out(1)?,
                    crate::raft::cluster::Move::new_deliver(0, false)?,
                    crate::raft::cluster::Move::new_deliver(0, false)?,
                ],
            )?,
    )?;
    let tmp1 = rt::settle(
        rt::catch(|| crate::raft::cluster::happens(
            m,
            &crate::raft::cluster::Move::new_restart(4)?,
            &Vec::<Int>::new(),
        )),
    )?;
    rt::expect_value(tmp1, Vec::<crate::raft::model::Message>::new())?;
    let tmp2 = rt::settle(
        rt::catch(|| Ok(
            rt::int::count(
                crate::raft::cluster::happens(
                        m,
                        &crate::raft::cluster::Move::new_lose(0)?,
                        &[5],
                    )?
                    .len(),
            ),
        )),
    )?;
    rt::expect_value(tmp2, 1)?;
    Ok(())
}

/// Test `raft.tests.moves.nothing_arrives_where_nothing_was_sent`, `raft/tests/moves.slg:86`.
pub fn nothing_arrives_where_nothing_was_sent(m: &mut Machine) -> R<()> {
    let tmp1 = rt::settle(
        rt::catch(|| crate::raft::cluster::happens(
            m,
            &crate::raft::cluster::Move::new_restart(1)?,
            &[98],
        )),
    )?;
    rt::expect_value(tmp1, Vec::<crate::raft::model::Message>::new())?;
    Ok(())
}
