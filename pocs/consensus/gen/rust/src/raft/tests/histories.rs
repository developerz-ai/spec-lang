//! Module `raft.tests.histories`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, R, Range};
use crate::machine::Machine;
use std::collections::BTreeSet;

/// Fn `raft.tests.histories.play`, `raft/tests/histories.slg:13`.
pub fn play(
    w: crate::raft::cluster::World,
    moves: Vec<crate::raft::cluster::Move>,
) -> R<crate::raft::cluster::World> {
    rt::list::fold(
        &moves,
        w.clone(),
        |
            now: crate::raft::cluster::World,
            r#move: crate::raft::cluster::Move,
        | -> R<crate::raft::cluster::World> {
            crate::raft::cluster::after(now.clone(), r#move.clone())
        },
    )
}

/// all that is under way between two servers arrives, and all they answer to it
///
/// Fn `raft.tests.histories.talk`, `raft/tests/histories.slg:16`.
pub fn talk(
    w: crate::raft::cluster::World,
    a: Int,
    b: Int,
) -> R<crate::raft::cluster::World> {
    rt::claim(
        crate::conform::server_no(&a)?,
        "argument `a` of raft.tests.histories.talk",
    )?;
    rt::claim(
        crate::conform::server_no(&b)?,
        "argument `b` of raft.tests.histories.talk",
    )?;
    let mut now: crate::raft::cluster::World = w.clone();
    let mut next: Vec<Int> = between(now.clone(), a, b)?;
    while rt::int::count(next.len()) > 0 {
        rt::budget::turn()?;
        now = crate::raft::cluster::after(
            now.clone(),
            crate::raft::cluster::Move::new_deliver(rt::list::at(&next, 0)?, false)?,
        )?;
        next = between(now.clone(), a, b)?;
    }
    Ok(now.clone())
}

/// Fn `raft.tests.histories.between`, `raft/tests/histories.slg:27`.
pub fn between(w: crate::raft::cluster::World, a: Int, b: Int) -> R<Vec<Int>> {
    rt::claim(
        crate::conform::server_no(&a)?,
        "argument `a` of raft.tests.histories.between",
    )?;
    rt::claim(
        crate::conform::server_no(&b)?,
        "argument `b` of raft.tests.histories.between",
    )?;
    rt::list::filter(
        &(Range {
            lo: 0,
            hi: rt::int::count(w.net.len()),
            inclusive: false,
        })
            .list()?,
        |i: Int| -> R<bool> {
            Ok(
                ((rt::list::at(&w.net, i)?.from == a)
                    && (rt::list::at(&w.net, i)?.to == b))
                    || ((rt::list::at(&w.net, i)?.from == b)
                        && (rt::list::at(&w.net, i)?.to == a)),
            )
        },
    )
}

/// the server stands for election until it does so in this term, and these vote; whoever led before is cut off
///
/// Fn `raft.tests.histories.led_by`, `raft/tests/histories.slg:30`.
pub fn led_by(
    w: crate::raft::cluster::World,
    no: Int,
    term: Int,
    votes: Vec<Int>,
) -> R<crate::raft::cluster::World> {
    rt::claim(
        crate::conform::server_no(&no)?,
        "argument `no` of raft.tests.histories.led_by",
    )?;
    rt::claim(
        crate::conform::term(&term)?,
        "argument `term` of raft.tests.histories.led_by",
    )?;
    rt::claim(
        crate::conform::list_server_no(&votes)?,
        "argument `votes` of raft.tests.histories.led_by",
    )?;
    let mut tmp1 = w.clone();
    let tmp2 = Vec::<crate::raft::model::Message>::new();
    tmp1.net = tmp2;
    let mut now: crate::raft::cluster::World = tmp1;
    while rt::list::map_at(&now.servers, &no)?.kept.term < term {
        rt::budget::turn()?;
        let mut tmp3 = now.clone();
        let tmp4 = Vec::<crate::raft::model::Message>::new();
        tmp3.net = tmp4;
        now = crate::raft::cluster::after(
            tmp3,
            crate::raft::cluster::Move::new_time_out(no)?,
        )?;
    }
    rt::list::fold(
        &votes,
        now.clone(),
        |all: crate::raft::cluster::World, n: Int| -> R<crate::raft::cluster::World> {
            talk(all.clone(), no, n)
        },
    )
}

/// Fn `raft.tests.histories.terms`, `raft/tests/histories.slg:37`.
pub fn terms(w: crate::raft::cluster::World, no: Int) -> R<Vec<Int>> {
    rt::claim(
        crate::conform::server_no(&no)?,
        "argument `no` of raft.tests.histories.terms",
    )?;
    let result: Vec<Int> = rt::list::map(
        &rt::list::map_at(&w.servers, &no)?.kept.log,
        |e: crate::raft::model::Entry| -> R<Int> { Ok(e.term) },
    )?;
    rt::claim(
        crate::conform::list_term(&result)?,
        "the result of raft.tests.histories.terms",
    )?;
    Ok(result)
}

/// figure 8: S1 leads in term 2 and shows its entry to S2 alone; S5 leads in term 3 and takes another
///
/// Fn `raft.tests.histories.figure_8_b`, `raft/tests/histories.slg:50`.
pub fn figure_8_b() -> R<crate::raft::cluster::World> {
    let one: crate::raft::cluster::World = led_by(
        crate::raft::cluster::founded(BTreeSet::from([1, 2, 3, 4, 5]))?,
        1,
        1,
        vec![2, 3, 4, 5],
    )?;
    let all: crate::raft::cluster::World = rt::list::fold(
        &[2, 3, 4, 5],
        crate::raft::cluster::after(
            one.clone(),
            crate::raft::cluster::Move::new_ask(1, 1)?,
        )?,
        |w: crate::raft::cluster::World, n: Int| -> R<crate::raft::cluster::World> {
            talk(w.clone(), 1, n)
        },
    )?;
    let a: crate::raft::cluster::World = talk(
        crate::raft::cluster::after(
            led_by(all.clone(), 1, 2, vec![3, 4])?,
            crate::raft::cluster::Move::new_ask(1, 2)?,
        )?,
        1,
        2,
    )?;
    crate::raft::cluster::after(
        led_by(a.clone(), 5, 3, vec![3, 4])?,
        crate::raft::cluster::Move::new_ask(5, 3)?,
    )
}

/// figure 8 (c): S1 leads again, in term 4, and its entry of term 2 comes to a majority
///
/// Fn `raft.tests.histories.figure_8_c`, `raft/tests/histories.slg:59`.
pub fn figure_8_c() -> R<crate::raft::cluster::World> {
    let again: crate::raft::cluster::World = led_by(
        play(
            figure_8_b()?,
            vec![
                crate::raft::cluster::Move::new_restart(1)?,
                crate::raft::cluster::Move::new_restart(5)?,
            ],
        )?,
        1,
        4,
        vec![2, 3],
    )?;
    rt::list::fold(
        &[2, 3],
        crate::raft::cluster::after(
            again.clone(),
            crate::raft::cluster::Move::new_beat(1)?,
        )?,
        |w: crate::raft::cluster::World, n: Int| -> R<crate::raft::cluster::World> {
            talk(w.clone(), 1, n)
        },
    )
}

/// the author's own example, as far as S2: S1 has added S5 and told S5 alone, then S2 leads without knowing it
///
/// Fn `raft.tests.histories.two_leaders_apart`, `raft/tests/histories.slg:85`.
pub fn two_leaders_apart() -> R<crate::raft::cluster::World> {
    let c: crate::raft::cluster::World = led_by(
        crate::raft::cluster::founded(BTreeSet::from([1, 2, 3, 4]))?,
        1,
        1,
        vec![2, 3],
    )?;
    let settled: crate::raft::cluster::World = rt::list::fold(
        &[2, 3, 4],
        crate::raft::cluster::after(
            c.clone(),
            crate::raft::cluster::Move::new_ask(1, 1)?,
        )?,
        |w: crate::raft::cluster::World, n: Int| -> R<crate::raft::cluster::World> {
            talk(w.clone(), 1, n)
        },
    )?;
    let d: crate::raft::cluster::World = talk(
        crate::raft::cluster::after(
            settled.clone(),
            crate::raft::cluster::Move::new_change(1, 5)?,
        )?,
        1,
        5,
    )?;
    led_by(d.clone(), 2, 2, vec![3, 4])
}

/// Test `raft.tests.histories.a_majority_makes_a_leader`, `raft/tests/histories.slg:39`.
pub fn a_majority_makes_a_leader(_m: &mut Machine) -> R<()> {
    let asked: crate::raft::cluster::World = crate::raft::cluster::after(
        crate::raft::cluster::START()?,
        crate::raft::cluster::Move::new_time_out(1)?,
    )?;
    rt::assert(
        (rt::list::map(
            &asked.net,
            |m_: crate::raft::model::Message| -> R<Int> { Ok(m_.to) },
        )? == vec![2, 3])
            && (!crate::raft::server::leads(rt::list::map_at(&asked.servers, &1)?)?),
    )?;
    let won: crate::raft::cluster::World = talk(asked.clone(), 1, 2)?;
    rt::assert(
        crate::raft::server::leads(rt::list::map_at(&won.servers, &1)?)?
            && (won.elected == rt::map_of(vec![(1, BTreeSet::from([1]))])),
    )?;
    let agreed: crate::raft::cluster::World = talk(
        crate::raft::cluster::after(
            won.clone(),
            crate::raft::cluster::Move::new_ask(1, 7)?,
        )?,
        1,
        2,
    )?;
    rt::assert(
        (rt::list::map_at(&agreed.servers, &1)?.commit == 1)
            && (rt::list::map_at(&agreed.servers, &2)?.commit == 0),
    )?;
    let known: crate::raft::cluster::World = talk(
        crate::raft::cluster::after(
            agreed.clone(),
            crate::raft::cluster::Move::new_beat(1)?,
        )?,
        1,
        2,
    )?;
    rt::assert(
        (rt::list::map_at(&known.servers, &2)?.commit == 1)
            && (rt::int::count(rt::list::map_at(&known.servers, &3)?.kept.log.len())
                == 1),
    )?;
    Ok(())
}

/// Test `raft.tests.histories.an_older_entry_on_a_majority_is_not_committed`, `raft/tests/histories.slg:66`.
pub fn an_older_entry_on_a_majority_is_not_committed(_m: &mut Machine) -> R<()> {
    let c: crate::raft::cluster::World = figure_8_c()?;
    rt::assert(
        crate::raft::server::leads(rt::list::map_at(&c.servers, &1)?)?
            && rt::list::all(
                &[1, 2, 3],
                |n: Int| -> R<bool> { Ok(terms(c.clone(), n)? == vec![0, 1, 2]) },
            )?,
    )?;
    rt::assert(
        (terms(c.clone(), 4)? == vec![0, 1]) && (terms(c.clone(), 5)? == vec![0, 1, 3]),
    )?;
    rt::assert(rt::list::map_at(&c.servers, &1)?.commit == 0)?;
    let d: crate::raft::cluster::World = led_by(c.clone(), 5, 5, vec![2, 3, 4])?;
    rt::assert(
        crate::raft::server::leads(rt::list::map_at(&d.servers, &5)?)?
            && rt::list::all(
                &[1, 2, 3, 4, 5],
                |n: Int| -> R<bool> { Ok(rt::list::map_at(&d.servers, &n)?.commit <= 1) },
            )?,
    )?;
    let over: crate::raft::cluster::World = rt::list::fold(
        &[1, 2, 3, 4],
        crate::raft::cluster::after(
            d.clone(),
            crate::raft::cluster::Move::new_beat(5)?,
        )?,
        |w: crate::raft::cluster::World, n: Int| -> R<crate::raft::cluster::World> {
            talk(w.clone(), 5, n)
        },
    )?;
    rt::assert(
        rt::list::all(
            &[1, 2, 3, 4, 5],
            |n: Int| -> R<bool> { Ok(terms(over.clone(), n)? == vec![0, 1, 3]) },
        )?,
    )?;
    Ok(())
}

/// Test `raft.tests.histories.an_entry_of_its_own_term_commits_the_older_one`, `raft/tests/histories.slg:78`.
pub fn an_entry_of_its_own_term_commits_the_older_one(_m: &mut Machine) -> R<()> {
    let e: crate::raft::cluster::World = rt::list::fold(
        &[2, 3],
        crate::raft::cluster::after(
            figure_8_c()?,
            crate::raft::cluster::Move::new_ask(1, 4)?,
        )?,
        |w: crate::raft::cluster::World, n: Int| -> R<crate::raft::cluster::World> {
            talk(w.clone(), 1, n)
        },
    )?;
    rt::assert(
        (rt::list::map_at(&e.servers, &1)?.commit == 3)
            && (terms(e.clone(), 3)? == vec![0, 1, 2, 4]),
    )?;
    let tried: crate::raft::cluster::World = led_by(e.clone(), 5, 5, vec![2, 3, 4])?;
    rt::assert(!crate::raft::server::leads(rt::list::map_at(&tried.servers, &5)?)?)?;
    Ok(())
}

/// S2 may not remove S1 before it has committed something itself, since S1 may still be adding S5: the correction of D§4.1
///
/// Test `raft.tests.histories.a_new_leader_waits_before_it_changes_the_cluster`, `raft/tests/histories.slg:93`.
pub fn a_new_leader_waits_before_it_changes_the_cluster(_m: &mut Machine) -> R<()> {
    let two: crate::raft::cluster::World = two_leaders_apart()?;
    rt::assert(
        (crate::raft::model::members(rt::list::map_at(&two.servers, &5)?.kept.log)?
            == BTreeSet::from([1, 2, 3, 4, 5]))
            && (rt::list::map_at(&two.servers, &1)?.commit == 1),
    )?;
    rt::assert(crate::raft::server::leads(rt::list::map_at(&two.servers, &2)?)?)?;
    rt::assert(
        crate::raft::cluster::after(
            two.clone(),
            crate::raft::cluster::Move::new_change(2, 1)?,
        )? == two,
    )?;
    let safe: crate::raft::cluster::World = talk(
        talk(
            crate::raft::cluster::after(
                two.clone(),
                crate::raft::cluster::Move::new_ask(2, 2)?,
            )?,
            2,
            3,
        )?,
        2,
        4,
    )?;
    let e: crate::raft::cluster::World = crate::raft::cluster::after(
        safe.clone(),
        crate::raft::cluster::Move::new_change(2, 1)?,
    )?;
    rt::assert(
        crate::raft::model::members(rt::list::map_at(&e.servers, &2)?.kept.log)?
            == BTreeSet::from([2, 3, 4]),
    )?;
    Ok(())
}
