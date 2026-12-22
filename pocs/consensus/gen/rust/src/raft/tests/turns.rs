//! Module `raft.tests.turns`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R};
use crate::machine::Machine;
use std::collections::BTreeSet;

/// a follower in term 2 that has two entries of term 1 and knows that both are committed
///
/// Fn `raft.tests.turns.follower`, `raft/tests/turns.slg:13`.
pub fn follower() -> R<crate::raft::model::Server> {
    let old: Vec<crate::raft::model::Entry> = vec![
        crate::raft::model::Entry::new(1, crate::raft::model::What::new_put(1)?)?,
        crate::raft::model::Entry::new(1, crate::raft::model::What::new_put(1)?)?,
    ];
    crate::raft::model::Server::new(
        crate::raft::model::Kept::new(
            Some(2),
            None,
            rt::list::concat(
                &crate::raft::server::fresh(crate::raft::server::FOUNDERS()?)?.kept.log,
                &old,
            ),
        )?,
        None,
        Some(2),
    )
}

/// server 1 leads in term 3 and has appended two values that nobody knows of
///
/// Fn `raft.tests.turns.leader`, `raft/tests/turns.slg:19`.
pub fn leader() -> R<crate::raft::model::Server> {
    let stood: crate::raft::model::Server = crate::raft::server::time_out(
            1,
            follower()?,
        )?
        .now;
    let won: crate::raft::model::Server = crate::raft::server::hear(
            1,
            stood.clone(),
            crate::raft::model::Message::new(
                2,
                1,
                3,
                crate::raft::model::Says::Vote {
                    yes: true,
                },
            )?,
        )?
        .now;
    Ok(
        crate::raft::server::append(
                1,
                crate::raft::server::append(
                        1,
                        won.clone(),
                        crate::raft::model::What::new_put(2)?,
                    )?
                    .now,
                crate::raft::model::What::new_put(3)?,
            )?
            .now,
    )
}

/// Fn `raft.tests.turns.asks`, `raft/tests/turns.slg:26`.
pub fn asks(
    from: Int,
    term: Int,
    last: crate::raft::model::Place,
) -> R<crate::raft::model::Message> {
    crate::raft::model::Message::new(
        from,
        2,
        term,
        crate::raft::model::Says::AskVote {
            last: last.clone(),
        },
    )
}

/// Fn `raft.tests.turns.answers`, `raft/tests/turns.slg:29`.
pub fn answers(
    from: Int,
    says: crate::raft::model::Says,
) -> R<crate::raft::model::Message> {
    crate::raft::model::Message::new(from, 1, 3, says.clone())
}

/// Test `raft.tests.turns.one_vote_in_a_term`, `raft/tests/turns.slg:31`.
pub fn one_vote_in_a_term(_m: &mut Machine) -> R<()> {
    let once: crate::raft::server::Turn = crate::raft::server::hear(
        2,
        follower()?,
        asks(3, 2, crate::raft::model::Place::new(1, 2)?)?,
    )?;
    rt::assert(
        (once.now.kept.vote == Opt::Some(3))
            && (once.says
                == vec![
                    crate::raft::model::Message::new(
                        2,
                        3,
                        2,
                        crate::raft::model::Says::Vote {
                            yes: true,
                        },
                    )?,
                ]),
    )?;
    let other: crate::raft::server::Turn = crate::raft::server::hear(
        2,
        once.now.clone(),
        asks(1, 2, crate::raft::model::Place::new(1, 2)?)?,
    )?;
    rt::assert(
        (other.now == once.now)
            && (other.says
                == vec![
                    crate::raft::model::Message::new(
                        2,
                        1,
                        2,
                        crate::raft::model::Says::Vote {
                            yes: false,
                        },
                    )?,
                ]),
    )?;
    rt::assert(
        crate::raft::server::hear(
            2,
            once.now.clone(),
            asks(3, 2, crate::raft::model::Place::new(1, 2)?)?,
        )? == once,
    )?;
    Ok(())
}

/// Test `raft.tests.turns.no_vote_for_the_past_nor_for_an_older_log`, `raft/tests/turns.slg:40`.
pub fn no_vote_for_the_past_nor_for_an_older_log(_m: &mut Machine) -> R<()> {
    let late: crate::raft::server::Turn = crate::raft::server::hear(
        2,
        follower()?,
        asks(3, 1, crate::raft::model::Place::new(1, 5)?)?,
    )?;
    rt::assert(
        late
            == crate::raft::server::Turn::new(
                follower()?,
                Some(
                    vec![
                        crate::raft::model::Message::new(
                            2,
                            3,
                            2,
                            crate::raft::model::Says::Vote {
                                yes: false,
                            },
                        )?,
                    ],
                ),
            )?,
    )?;
    let older: crate::raft::server::Turn = crate::raft::server::hear(
        2,
        follower()?,
        asks(3, 4, crate::raft::model::Place::new(0, 5)?)?,
    )?;
    rt::assert((older.now.kept.term == 4) && (older.now.kept.vote == Opt::None))?;
    Ok(())
}

/// whoever led before does not know that its term is over: nothing of its message is taken (§5.1)
///
/// Test `raft.tests.turns.a_leader_whose_term_is_over_is_refused`, `raft/tests/turns.slg:47`.
pub fn a_leader_whose_term_is_over_is_refused(_m: &mut Machine) -> R<()> {
    let over: crate::raft::model::Says = crate::raft::model::Says::new_append(
        crate::raft::model::Place::new(1, 2)?,
        vec![crate::raft::model::Entry::new(1, crate::raft::model::What::new_put(9)?)?],
        2,
    )?;
    let late: crate::raft::server::Turn = crate::raft::server::hear(
        2,
        follower()?,
        crate::raft::model::Message::new(1, 2, 1, over.clone())?,
    )?;
    rt::assert(
        late
            == crate::raft::server::Turn::new(
                follower()?,
                Some(
                    vec![
                        crate::raft::model::Message::new(
                            2,
                            1,
                            2,
                            crate::raft::model::Says::new_appended(Opt::None)?,
                        )?,
                    ],
                ),
            )?,
    )?;
    Ok(())
}

/// only an entry that differs goes, with all after it (figure 2, AppendEntries 3)
///
/// Test `raft.tests.turns.a_message_that_shows_less_cuts_nothing_off`, `raft/tests/turns.slg:54`.
pub fn a_message_that_shows_less_cuts_nothing_off(_m: &mut Machine) -> R<()> {
    let less: crate::raft::model::Says = crate::raft::model::Says::new_append(
        crate::raft::model::Place::new(0, 0)?,
        vec![crate::raft::model::Entry::new(1, crate::raft::model::What::new_put(1)?)?],
        0,
    )?;
    let late: crate::raft::server::Turn = crate::raft::server::hear(
        2,
        follower()?,
        crate::raft::model::Message::new(1, 2, 2, less.clone())?,
    )?;
    rt::assert(
        late
            == crate::raft::server::Turn::new(
                follower()?,
                Some(
                    vec![
                        crate::raft::model::Message::new(
                            2,
                            1,
                            2,
                            crate::raft::model::Says::new_appended(Opt::Some(1))?,
                        )?,
                    ],
                ),
            )?,
    )?;
    Ok(())
}

/// Test `raft.tests.turns.a_vote_that_comes_late_does_not_count`, `raft/tests/turns.slg:62`.
pub fn a_vote_that_comes_late_does_not_count(_m: &mut Machine) -> R<()> {
    let again: crate::raft::model::Server = crate::raft::server::time_out(
            1,
            crate::raft::server::time_out(1, follower()?)?.now,
        )?
        .now;
    rt::assert(again.kept.term == 4)?;
    rt::assert(
        crate::raft::server::hear(
            1,
            again.clone(),
            answers(
                2,
                crate::raft::model::Says::Vote {
                    yes: true,
                },
            )?,
        )? == crate::raft::server::Turn::new(again.clone(), None)?,
    )?;
    Ok(())
}

/// Test `raft.tests.turns.whoever_is_not_in_the_cluster_waits`, `raft/tests/turns.slg:68`.
pub fn whoever_is_not_in_the_cluster_waits(_m: &mut Machine) -> R<()> {
    let tmp1 = rt::settle(rt::catch(|| crate::raft::server::time_out(4, follower()?)))?;
    rt::expect_value(tmp1, crate::raft::server::Turn::new(follower()?, None)?)?;
    Ok(())
}

/// one entry earlier for each refusal, down to the first, which every log has
///
/// Test `raft.tests.turns.a_leader_shows_each_server_what_it_lacks`, `raft/tests/turns.slg:72`.
pub fn a_leader_shows_each_server_what_it_lacks(_m: &mut Machine) -> R<()> {
    let shown: Vec<crate::raft::model::Message> = crate::raft::server::beat(
        1,
        leader()?,
    )?;
    let log: Vec<crate::raft::model::Entry> = leader()?.kept.log;
    rt::assert(
        rt::list::map(&shown, |m_: crate::raft::model::Message| -> R<Int> { Ok(m_.to) })?
            == vec![2, 3],
    )?;
    rt::assert(
        rt::list::at(&shown, 0)?.says
            == crate::raft::model::Says::new_append(
                crate::raft::model::Place::new(1, 2)?,
                rt::list::drop(&log, 3)?,
                2,
            )?,
    )?;
    let once: crate::raft::server::Turn = crate::raft::server::hear(
        1,
        leader()?,
        answers(2, crate::raft::model::Says::new_appended(Opt::None)?)?,
    )?;
    rt::assert(
        rt::list::map(
            &once.says,
            |m_: crate::raft::model::Message| -> R<Int> { Ok(m_.to) },
        )? == vec![2],
    )?;
    rt::assert(
        rt::list::at(&once.says, 0)?.says
            == crate::raft::model::Says::new_append(
                crate::raft::model::Place::new(1, 1)?,
                rt::list::drop(&log, 2)?,
                2,
            )?,
    )?;
    let twice: crate::raft::server::Turn = crate::raft::server::hear(
        1,
        once.now.clone(),
        answers(2, crate::raft::model::Says::new_appended(Opt::None)?)?,
    )?;
    rt::assert(
        rt::list::at(&twice.says, 0)?.says
            == crate::raft::model::Says::new_append(
                crate::raft::model::Place::new(0, 0)?,
                rt::list::drop(&log, 1)?,
                2,
            )?,
    )?;
    rt::assert(
        crate::raft::server::hear(
            1,
            twice.now.clone(),
            answers(2, crate::raft::model::Says::new_appended(Opt::None)?)?,
        )? == twice,
    )?;
    Ok(())
}

/// Test `raft.tests.turns.what_a_majority_holds_is_committed`, `raft/tests/turns.slg:86`.
pub fn what_a_majority_holds_is_committed(_m: &mut Machine) -> R<()> {
    let held: crate::raft::server::Turn = crate::raft::server::hear(
        1,
        leader()?,
        answers(2, crate::raft::model::Says::new_appended(Opt::Some(4))?)?,
    )?;
    rt::assert(
        (held.now.commit == 4)
            && (held.says == Vec::<crate::raft::model::Message>::new()),
    )?;
    rt::assert(
        rt::list::at(&crate::raft::server::beat(1, held.now.clone())?, 0)?.says
            == crate::raft::model::Says::new_append(
                crate::raft::model::Place::new(3, 4)?,
                Vec::<crate::raft::model::Entry>::new(),
                4,
            )?,
    )?;
    Ok(())
}

/// Test `raft.tests.turns.an_answer_that_comes_late_takes_nothing_back`, `raft/tests/turns.slg:92`.
pub fn an_answer_that_comes_late_takes_nothing_back(_m: &mut Machine) -> R<()> {
    let held: crate::raft::model::Server = crate::raft::server::hear(
            1,
            leader()?,
            answers(2, crate::raft::model::Says::new_appended(Opt::Some(4))?)?,
        )?
        .now;
    rt::assert(
        crate::raft::server::hear(
                1,
                held.clone(),
                answers(2, crate::raft::model::Says::new_appended(Opt::Some(3))?)?,
            )?
            .now == held,
    )?;
    Ok(())
}

/// Test `raft.tests.turns.one_change_of_the_cluster_at_a_time`, `raft/tests/turns.slg:97`.
pub fn one_change_of_the_cluster_at_a_time(_m: &mut Machine) -> R<()> {
    rt::assert(
        crate::raft::server::change(1, leader()?, 4)?
            == crate::raft::server::Turn::new(leader()?, None)?,
    )?;
    let settled: crate::raft::model::Server = crate::raft::server::hear(
            1,
            leader()?,
            answers(2, crate::raft::model::Says::new_appended(Opt::Some(4))?)?,
        )?
        .now;
    let first: crate::raft::model::Server = crate::raft::server::change(
            1,
            settled.clone(),
            4,
        )?
        .now;
    rt::assert(
        (crate::raft::model::members(first.kept.log.clone())?
            == BTreeSet::from([1, 2, 3, 4])) && (first.commit == 4),
    )?;
    rt::assert(
        crate::raft::server::change(1, first.clone(), 5)?
            == crate::raft::server::Turn::new(first.clone(), None)?,
    )?;
    Ok(())
}

/// a cluster of one agrees with itself, and cannot lose its last server
///
/// Test `raft.tests.turns.a_cluster_of_one`, `raft/tests/turns.slg:106`.
pub fn a_cluster_of_one(_m: &mut Machine) -> R<()> {
    let one: crate::raft::model::Server = crate::raft::server::append(
            1,
            crate::raft::server::time_out(
                    1,
                    crate::raft::server::fresh(BTreeSet::from([1]))?,
                )?
                .now,
            crate::raft::model::What::new_put(1)?,
        )?
        .now;
    rt::assert(one.commit == 1)?;
    rt::assert(
        crate::raft::server::change(1, one.clone(), 1)?
            == crate::raft::server::Turn::new(one.clone(), None)?,
    )?;
    let two: crate::raft::model::Server = crate::raft::server::change(1, one.clone(), 2)?
        .now;
    rt::assert(
        (crate::raft::model::members(two.kept.log.clone())? == BTreeSet::from([1, 2]))
            && (two.commit == 1),
    )?;
    let both: crate::raft::model::Server = crate::raft::server::hear(
            1,
            two.clone(),
            crate::raft::model::Message::new(
                2,
                1,
                1,
                crate::raft::model::Says::new_appended(Opt::Some(2))?,
            )?,
        )?
        .now;
    rt::assert(
        crate::raft::model::members(
            crate::raft::server::change(1, both.clone(), 2)?.now.kept.log,
        )? == BTreeSet::from([1]),
    )?;
    Ok(())
}
